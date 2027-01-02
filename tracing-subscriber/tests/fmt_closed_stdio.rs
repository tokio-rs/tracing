//! Writing internal error diagnostics to stderr when stdout and stderr pipes
//! are closed must not panic.
#![cfg(feature = "fmt")]

use std::{
    env, fmt,
    io::{self, BufRead, BufReader, Read, Write},
    process::{Command, Stdio},
};
use tracing::Level;
use tracing_subscriber::{
    field::RecordFields,
    fmt::{format::Writer, FormatFields},
    layer::SubscriberExt,
    Registry,
};

const CHILD_MODE_ENV: &str = "TRACING_SUBSCRIBER_CLOSED_STDIO_CHILD";
const READY_MARKER: &str = "__TRACING_SUBSCRIBER_CLOSED_STDIO_READY__";

struct AlwaysFormatErr;

impl fmt::Debug for AlwaysFormatErr {
    fn fmt(&self, _f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Err(fmt::Error)
    }
}

struct FailingFormatFields;

impl<'writer> FormatFields<'writer> for FailingFormatFields {
    fn format_fields<R: RecordFields>(&self, _writer: Writer<'writer>, _fields: R) -> fmt::Result {
        Err(fmt::Error)
    }
}

fn run_child(mode: &str) -> (std::process::ExitStatus, String) {
    let exe = env::current_exe().expect("failed to locate test binary");
    let mut child = Command::new(exe)
        .args(["--exact", "closed_stdio_child", "--nocapture"])
        .env(CHILD_MODE_ENV, mode)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to spawn child test process");

    let stdout = child.stdout.take().expect("child stdout not piped");
    let mut reader = BufReader::new(stdout);
    let mut line = String::new();
    let mut saw_ready = false;
    while reader.read_line(&mut line).unwrap_or(0) > 0 {
        if line.trim() == READY_MARKER {
            saw_ready = true;
            break;
        }
        line.clear();
    }
    assert!(saw_ready, "child never signaled readiness");

    // Close the read end of stdout so writes to stdout fail with EPIPE / broken pipe.
    drop(reader);

    let stderr = if mode == "both" {
        // Also close the read end of stderr so writes to stderr fail as well.
        drop(child.stderr.take());
        None
    } else {
        child.stderr.take()
    };

    // Closing stdin releases the child to emit tracing events.
    drop(child.stdin.take());

    let mut stderr_output = String::new();
    if let Some(mut err) = stderr {
        let _ = err.read_to_string(&mut stderr_output);
    }

    let status = child.wait().expect("failed to wait on child process");
    (status, stderr_output)
}

#[test]
fn closed_stdio_child() {
    let Ok(mode) = env::var(CHILD_MODE_ENV) else {
        return;
    };

    {
        let mut out = io::stdout();
        let _ = writeln!(out, "{}", READY_MARKER);
        let _ = out.flush();
    }

    // Wait for the parent to close the pipe read end(s) and close our stdin.
    let mut sink = Vec::new();
    let _ = io::stdin().read_to_end(&mut sink);

    let subscriber = tracing_subscriber::fmt()
        .with_max_level(Level::INFO)
        .with_ansi(false)
        .finish();

    tracing::subscriber::with_default(subscriber, || {
        // 1. Triggers stdout write failure -> internal error diagnostic to stderr.
        tracing::info!("event on closed stdout");
        // 2. Triggers event formatting failure -> fallback write failure -> stderr.
        tracing::info!(bad = ?AlwaysFormatErr, "event with format error");
    });

    // 3. Triggers span field formatting failure -> internal error diagnostic to stderr.
    let failing_fields_subscriber = Registry::default().with(
        tracing_subscriber::fmt::layer()
            .fmt_fields(FailingFormatFields)
            .with_ansi(false),
    );
    tracing::subscriber::with_default(failing_fields_subscriber, || {
        let _span = tracing::info_span!("span_with_format_error", key = "value");
    });

    if mode == "both" || mode == "stdout" {
        // Exit before libtest prints its summary to the closed stdout pipe.
        std::process::exit(0);
    }
}

#[test]
fn closed_stdout_and_stderr_do_not_panic() {
    let (status, _) = run_child("both");
    assert!(
        status.success(),
        "child panicked or aborted when stdout and stderr were closed: {:?}",
        status
    );
}

#[test]
fn closed_stdout_only_still_reports_internal_error_to_stderr() {
    let (status, stderr) = run_child("stdout");
    assert!(
        status.success(),
        "child failed when only stdout was closed: {:?}\nstderr:\n{}",
        status,
        stderr
    );
    assert!(
        stderr.contains(
            "[tracing-subscriber] Unable to write an event to the Writer for this Subscriber!"
        ),
        "expected event write error diagnostic on stderr, got:\n{}",
        stderr
    );
    assert!(
        stderr.contains(
            "[tracing-subscriber] Unable to write an \"event formatting error\" to the Writer for this Subscriber!"
        ),
        "expected event formatting error diagnostic on stderr, got:\n{}",
        stderr
    );
    assert!(
        stderr.contains("[tracing-subscriber] Unable to format the following event, ignoring:"),
        "expected span formatting error diagnostic on stderr, got:\n{}",
        stderr
    );
}

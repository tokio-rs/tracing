//! Events emitted from a thread-local destructor must not abort the process
//! when an `EnvFilter` with span directives checks its per-thread span scope.
#![cfg(all(feature = "env-filter", feature = "fmt"))]

use std::{io, sync::Mutex};

static OUTPUT: Mutex<Vec<u8>> = Mutex::new(Vec::new());

struct OutputWriter;

impl io::Write for OutputWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        OUTPUT.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct LogOnDrop;

impl Drop for LogOnDrop {
    fn drop(&mut self) {
        // Not enabled by a static directive, so `EnvFilter` checks its span scope.
        tracing::debug!("debug outside of span");
        tracing::info!("thread-local dropped");
    }
}

thread_local! {
    static LOG_ON_DROP: LogOnDrop = const { LogOnDrop };
}

#[test]
fn event_from_thread_local_destructor() {
    tracing_subscriber::fmt()
        .with_env_filter("info,[span]=debug")
        .with_writer(|| OutputWriter)
        .init();

    std::thread::spawn(|| {
        // Thread-local destructors run in reverse order of first use. Touch
        // `LOG_ON_DROP` before `EnvFilter` first checks its span scope, so that
        // the thread ID used by that scope is released before `LogOnDrop::drop`
        // runs.
        LOG_ON_DROP.with(|_| {});
        tracing::debug!("thread started");
    })
    .join()
    .unwrap();

    let output = String::from_utf8(OUTPUT.lock().unwrap().clone()).unwrap();
    assert!(output.contains("thread-local dropped"), "{}", output);
    assert!(!output.contains("debug outside of span"), "{}", output);
}

#![cfg(feature = "fmt")]
//! Checks that the `fmt` layer does not hold a writer while formatting an event.
//!
//! This test lives in its own file because nested events are only recorded when
//! the subscriber is set as the global default.

use std::{
    fmt, io,
    sync::{mpsc, Arc, Mutex},
    thread,
    time::Duration,
};

#[derive(Clone, Default)]
struct Buf(Arc<Mutex<Vec<u8>>>);

impl io::Write for Buf {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Emits an event when formatted.
struct LogsInDebug;

impl fmt::Debug for LogsInDebug {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        tracing::info!("nested");
        f.write_str("LogsInDebug")
    }
}

#[test]
fn event_emitted_while_formatting_does_not_deadlock() {
    let buf = Buf::default();
    // The `Mutex` is locked for as long as the writer made from it is alive.
    tracing_subscriber::fmt()
        .with_writer(Mutex::new(buf.clone()))
        .with_ansi(false)
        .without_time()
        .with_target(false)
        .init();

    // Emit the event in another thread, so that a deadlock fails the test
    // rather than hanging it.
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        tracing::info!(value = ?LogsInDebug, "outer");
        tx.send(()).unwrap();
    });
    rx.recv_timeout(Duration::from_secs(10))
        .expect("emitting an event while formatting another one should not deadlock");

    let output = String::from_utf8(buf.0.lock().unwrap().clone()).unwrap();
    assert_eq!(output, " INFO nested\n INFO outer value=LogsInDebug\n");
}

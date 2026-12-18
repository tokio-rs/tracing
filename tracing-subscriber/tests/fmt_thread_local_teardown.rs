//! Events emitted from a thread-local destructor must still be written by the
//! fmt layer, even after the layer's own thread-local buffer is destroyed.
#![cfg(feature = "fmt")]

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
        tracing::info!("thread-local dropped");
    }
}

thread_local! {
    static LOG_ON_DROP: LogOnDrop = const { LogOnDrop };
}

#[test]
fn event_from_thread_local_destructor() {
    tracing_subscriber::fmt()
        .with_writer(|| OutputWriter)
        .init();

    std::thread::spawn(|| {
        // Thread-local destructors run in reverse order of first use. Touch
        // `LOG_ON_DROP` before the first event, so that the fmt layer's buffer
        // is destroyed before `LogOnDrop::drop` runs.
        LOG_ON_DROP.with(|_| {});
        tracing::info!("thread started");
    })
    .join()
    .unwrap();

    let output = String::from_utf8(OUTPUT.lock().unwrap().clone()).unwrap();
    assert!(output.contains("thread-local dropped"), "{}", output);
}

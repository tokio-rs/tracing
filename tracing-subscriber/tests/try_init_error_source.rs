//! `TryInitError` must expose the error that caused it through
//! `Error::source`, so callers can tell why initialization failed.
#![cfg(all(feature = "std", feature = "tracing-log"))]

use std::error::Error;
use tracing_log::log_tracer::SetLoggerError;
use tracing_subscriber::util::SubscriberInitExt;

struct NopLogger;

impl log::Log for NopLogger {
    fn enabled(&self, _: &log::Metadata<'_>) -> bool {
        false
    }

    fn log(&self, _: &log::Record<'_>) {}

    fn flush(&self) {}
}

static NOP_LOGGER: NopLogger = NopLogger;

#[test]
fn try_init_error_source_is_set_logger_error() {
    // Another `log` logger is already installed, so initializing the `log`
    // compatibility layer in `try_init` fails.
    log::set_logger(&NOP_LOGGER).expect("no logger should be set yet");

    let err = tracing_subscriber::registry()
        .try_init()
        .expect_err("`try_init` should fail when a `log` logger is already set");

    let source = err.source().expect("`TryInitError` should have a source");
    assert!(
        source.is::<SetLoggerError>(),
        "expected the source to be a `SetLoggerError`, got: {:?}",
        source
    );
}

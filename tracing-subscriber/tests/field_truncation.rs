#![cfg(all(feature = "fmt", feature = "std"))]

use std::{
    io,
    sync::{Arc, Mutex},
};
use tracing_subscriber::field::MakeExt;
use tracing_subscriber::fmt::format::DefaultFields;

#[derive(Clone, Default)]
struct Buf(Arc<Mutex<Vec<u8>>>);

struct BufGuard(Arc<Mutex<Vec<u8>>>);

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Buf {
    type Writer = BufGuard;
    fn make_writer(&'a self) -> Self::Writer {
        BufGuard(self.0.clone())
    }
}

impl io::Write for BufGuard {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Buf {
    fn as_string(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }
}

#[test]
fn fmt_fields_truncates_long_values() {
    let buf = Buf::default();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(buf.clone())
        .with_ansi(false)
        .without_time()
        .with_target(false)
        .with_level(false)
        .fmt_fields(DefaultFields::new().truncated(10))
        .finish();

    tracing::subscriber::with_default(subscriber, || {
        tracing::info!(value = "this is a very long field value", "hello");
    });

    let out = buf.as_string();
    assert!(
        out.contains("this is a ..."),
        "expected truncated value in output, was: {}",
        out
    );
    assert!(out.contains("hello"), "output was: {}", out);
    assert!(
        !out.contains("this is a very long field value"),
        "output should have been truncated, was: {}",
        out
    );
}

#[test]
fn fmt_fields_truncates_unicode_without_panicking() {
    let buf = Buf::default();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(buf.clone())
        .with_ansi(false)
        .without_time()
        .with_target(false)
        .with_level(false)
        .fmt_fields(DefaultFields::new().truncated(4))
        .finish();

    tracing::subscriber::with_default(subscriber, || {
        tracing::info!(value = "café🐈hello", "hi");
    });

    let out = buf.as_string();
    // "café🐈hello" is 10 chars; truncated to 4 chars gives "caf\\u{e9}..."
    assert!(
        out.contains("caf\u{e9}..."),
        "expected unicode-safe truncation in output, was: {}",
        out
    );
    assert!(
        !out.contains("café🐈hello"),
        "output should have been truncated, was: {}",
        out
    );
}

#[test]
fn fmt_fields_does_not_truncate_short_values() {
    let buf = Buf::default();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(buf.clone())
        .with_ansi(false)
        .without_time()
        .with_target(false)
        .with_level(false)
        .fmt_fields(DefaultFields::new().truncated(100))
        .finish();

    tracing::subscriber::with_default(subscriber, || {
        tracing::info!(value = "short", "hello");
    });

    let out = buf.as_string();
    assert!(
        out.contains("value=\"short\"") || out.contains("value=short"),
        "expected untruncated value in output, was: {}",
        out
    );
}

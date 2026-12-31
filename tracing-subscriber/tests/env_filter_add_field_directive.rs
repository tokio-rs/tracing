#![cfg(feature = "env-filter")]

use tracing::{subscriber::with_default, Level};
use tracing_mock::{expect, subscriber};
use tracing_subscriber::{filter::EnvFilter, prelude::*};

/// A directive naming only a field also enables everything inside spans that
/// have the field, however it was added to the filter.
fn assert_enables_events_in_span(filter: EnvFilter) {
    let (subscriber, finished) = subscriber::mock()
        .enter(expect::span().named("span1"))
        .event(expect::event().at_level(Level::DEBUG))
        .exit(expect::span().named("span1"))
        .only()
        .run_with_handle();
    let subscriber = subscriber.with(filter);

    with_default(subscriber, || {
        tracing::info_span!("span1", user = 1).in_scope(|| tracing::debug!("enabled"));
        tracing::debug!("disabled");
    });

    finished.assert_finished();
}

#[test]
fn parsed_field_directive() {
    assert_enables_events_in_span("[{user}]=debug".parse().unwrap());
}

#[test]
fn added_field_directive() {
    let filter = EnvFilter::default().add_directive("[{user}]=debug".parse().unwrap());
    assert_enables_events_in_span(filter);
}

#[test]
fn field_directive_is_displayed_once() {
    let parsed: EnvFilter = "[{user}]=debug".parse().unwrap();
    assert_eq!(parsed.to_string(), "[{user}]=debug");

    let replaced = parsed.add_directive("[{user}]=trace".parse().unwrap());
    assert_eq!(replaced.to_string(), "[{user}]=trace");
}

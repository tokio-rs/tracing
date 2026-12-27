#![cfg(feature = "env-filter")]

use tracing::subscriber::with_default;
use tracing_mock::{expect, subscriber};
use tracing_subscriber::{
    filter::{EnvFilter, Targets},
    prelude::*,
};

#[test]
fn directive_with_multiple_fields() {
    let filter: EnvFilter = "[span1{a=1,b=2}]=debug"
        .parse()
        .expect("directive with two fields should parse");
    let (subscriber, finished) = subscriber::mock()
        .enter(expect::span().named("span1"))
        .event(expect::event().at_level(tracing::Level::DEBUG))
        .exit(expect::span().named("span1"))
        .only()
        .run_with_handle();
    let subscriber = subscriber.with(filter);

    with_default(subscriber, || {
        tracing::info_span!("span1", a = 1, b = 2).in_scope(|| tracing::debug!("enabled"));
    });

    finished.assert_finished();
}

#[test]
fn multiple_fields_among_other_directives() {
    let filter = EnvFilter::builder().parse_lossy("warn,app[span1{a=1,b=2}]=debug,other=info");
    assert_eq!(filter.to_string().split(',').count(), 4, "{filter}");

    let reparsed: EnvFilter = filter.to_string().parse().expect("should round-trip");
    assert_eq!(filter.to_string(), reparsed.to_string());
}

#[test]
fn targets_with_multiple_fields() {
    let targets: Targets = "warn,app[{a,b}]=debug"
        .parse()
        .expect("directive with two fields should parse");
    assert_eq!(targets.to_string().parse::<Targets>().unwrap(), targets);
}

#[test]
fn unclosed_brace_does_not_swallow_following_directives() {
    let filter = EnvFilter::builder().parse_lossy("[span1{a=1,other=info");
    assert_eq!(filter.to_string(), "other=info");
}

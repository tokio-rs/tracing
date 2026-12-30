#![cfg(feature = "registry")]
use tracing_subscriber::{
    filter::{LevelFilter, Targets},
    layer::Layer,
    registry::Registry,
};

#[test]
fn overriding_directive_lowers_max_level_hint() {
    let targets = Targets::new()
        .with_target("foo", LevelFilter::TRACE)
        .with_target("foo", LevelFilter::OFF);
    assert_eq!(
        <Targets as Layer<Registry>>::max_level_hint(&targets),
        Some(LevelFilter::OFF)
    );
}

#[test]
fn overriding_directives_preserves_the_highest_remaining_level() {
    let targets = Targets::new()
        .with_target("foo", LevelFilter::TRACE)
        .with_target("bar", LevelFilter::TRACE)
        .with_target("baz", LevelFilter::INFO)
        .with_target("foo", LevelFilter::OFF);
    let hint = |t: &Targets| <Targets as Layer<Registry>>::max_level_hint(t);
    assert_eq!(hint(&targets), Some(LevelFilter::TRACE));
    let targets = targets.with_target("bar", LevelFilter::WARN);
    assert_eq!(hint(&targets), Some(LevelFilter::INFO));
    let targets = targets.with_target("foo", LevelFilter::DEBUG);
    assert_eq!(hint(&targets), Some(LevelFilter::DEBUG));
}

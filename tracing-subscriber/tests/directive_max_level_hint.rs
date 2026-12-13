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

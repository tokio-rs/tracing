#![cfg(feature = "registry")]

use tracing::{subscriber::with_default, Event, Level, Metadata};
use tracing_mock::{expect, layer};
use tracing_subscriber::{
    filter::{FilterExt, LevelFilter},
    layer::{Context, Filter},
    prelude::*,
    Registry,
};

/// Rejects events with the "noisy" target once their values are known.
struct DropNoisy;

impl<S> Filter<S> for DropNoisy {
    fn enabled(&self, _: &Metadata<'_>, _: &Context<'_, S>) -> bool {
        true
    }

    fn event_enabled(&self, event: &Event<'_>, _: &Context<'_, S>) -> bool {
        event.metadata().target() != "noisy"
    }
}

fn assert_filters<F>(filter: F)
where
    F: Filter<Registry> + Send + Sync + 'static,
{
    let (layer, handle) = layer::mock()
        .event(expect::event().with_target("quiet").at_level(Level::INFO))
        .event(expect::event().with_target("noisy").at_level(Level::ERROR))
        .only()
        .run_with_handle();
    let subscriber = tracing_subscriber::registry().with(layer.with_filter(filter));

    with_default(subscriber, || {
        // Too verbose for `ERROR`, and rejected by `DropNoisy`.
        tracing::info!(target: "noisy", "disabled");
        tracing::info!(target: "quiet", "enabled by DropNoisy");
        tracing::error!(target: "noisy", "enabled by ERROR");
    });

    handle.assert_finished();
}

#[test]
fn or_ignores_event_enabled_of_a_disabled_filter() {
    assert_filters(FilterExt::<Registry>::or(LevelFilter::ERROR, DropNoisy));
}

#[test]
fn or_is_symmetric() {
    assert_filters(FilterExt::<Registry>::or(DropNoisy, LevelFilter::ERROR));
}

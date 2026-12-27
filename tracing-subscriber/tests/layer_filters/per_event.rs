use tracing::{subscriber::Interest, Level};
use tracing_mock::{expect, layer};
use tracing_subscriber::{field::Visit, layer::Filter, prelude::*};

struct FilterEvent;

impl<S> Filter<S> for FilterEvent {
    fn enabled(
        &self,
        _meta: &tracing::Metadata<'_>,
        _cx: &tracing_subscriber::layer::Context<'_, S>,
    ) -> bool {
        true
    }

    fn event_enabled(
        &self,
        event: &tracing::Event<'_>,
        _cx: &tracing_subscriber::layer::Context<'_, S>,
    ) -> bool {
        struct ShouldEnable(bool);
        impl Visit for ShouldEnable {
            fn record_bool(&mut self, field: &tracing_core::Field, value: bool) {
                if field.name() == "enable" {
                    self.0 = value;
                }
            }

            fn record_debug(
                &mut self,
                _field: &tracing_core::Field,
                _value: &dyn core::fmt::Debug,
            ) {
            }
        }
        let mut should_enable = ShouldEnable(false);
        event.record(&mut should_enable);
        should_enable.0
    }
}

#[test]
fn per_layer_event_field_filtering() {
    let (expect, handle) = layer::mock()
        .event(expect::event().at_level(Level::TRACE))
        .event(expect::event().at_level(Level::INFO))
        .only()
        .run_with_handle();

    let _subscriber = tracing_subscriber::registry()
        .with(expect.with_filter(FilterEvent))
        .set_default();

    tracing::trace!(enable = true, "hello trace");
    tracing::debug!("hello debug");
    tracing::info!(enable = true, "hello info");
    tracing::warn!(enable = false, "hello warn");
    tracing::error!("hello error");

    handle.assert_finished();
}

/// A filter that is always interested in every callsite, so `enabled` is
/// skipped for cached callsites, but rejects some events in `event_enabled`.
struct AlwaysInterested(&'static str);

impl<S> Filter<S> for AlwaysInterested {
    fn enabled(
        &self,
        _meta: &tracing::Metadata<'_>,
        _cx: &tracing_subscriber::layer::Context<'_, S>,
    ) -> bool {
        true
    }

    fn callsite_enabled(&self, _meta: &'static tracing::Metadata<'static>) -> Interest {
        Interest::always()
    }

    fn event_enabled(
        &self,
        event: &tracing::Event<'_>,
        _cx: &tracing_subscriber::layer::Context<'_, S>,
    ) -> bool {
        event.metadata().target() != self.0
    }
}

// Regression test for https://github.com/tokio-rs/tracing/issues/3742: with
// `Interest::always()`, `enabled` is not called, so the debug assertions in
// `FilterState` must not assume the filter map is empty when `event_enabled`
// rejects an event.
#[test]
fn always_interested_filter_rejecting_in_event_enabled() {
    let (expect, handle) = layer::mock()
        .event(expect::event().at_level(Level::INFO))
        .only()
        .run_with_handle();

    let _subscriber = tracing_subscriber::registry()
        .with(expect.with_filter(AlwaysInterested("noisy")))
        .set_default();

    tracing::info!(target: "noisy", "dropped by the filter");
    tracing::info!(target: "good", "should be printed");

    handle.assert_finished();
}

#[test]
fn always_interested_outer_filter_rejecting_in_event_enabled() {
    let (inner, inner_handle) = layer::named("inner")
        .event(expect::event().at_level(Level::INFO))
        .event(expect::event().at_level(Level::INFO))
        .only()
        .run_with_handle();
    let (outer, outer_handle) = layer::named("outer")
        .event(expect::event().at_level(Level::INFO))
        .only()
        .run_with_handle();

    let _subscriber = tracing_subscriber::registry()
        .with(inner.with_filter(AlwaysInterested("never-matches")))
        .with(outer.with_filter(AlwaysInterested("noisy")))
        .set_default();

    tracing::info!(target: "noisy", "dropped by the outer filter");
    tracing::info!(target: "good", "should be printed by both");

    inner_handle.assert_finished();
    outer_handle.assert_finished();
}

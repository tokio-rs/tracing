#![cfg(feature = "registry")]

use std::sync::{Arc, Mutex};
use tracing::{subscriber::with_default, Event, Metadata, Subscriber};
use tracing_subscriber::{layer::Context, prelude::*, registry, Layer};

struct TrackingLayer {
    enabled: bool,
    event_enabled_count: Arc<Mutex<usize>>,
    event_enabled: bool,
    on_event_count: Arc<Mutex<usize>>,
}

impl<C> Layer<C> for TrackingLayer
where
    C: Subscriber + Send + Sync + 'static,
{
    fn enabled(&self, _metadata: &Metadata<'_>, _ctx: Context<'_, C>) -> bool {
        self.enabled
    }

    fn event_enabled(&self, _event: &Event<'_>, _ctx: Context<'_, C>) -> bool {
        *self.event_enabled_count.lock().unwrap() += 1;
        self.event_enabled
    }

    fn on_event(&self, _event: &Event<'_>, _ctx: Context<'_, C>) {
        *self.on_event_count.lock().unwrap() += 1;
    }
}

#[test]
fn event_enabled_is_only_called_once() {
    let event_enabled_count = Arc::new(Mutex::default());
    let count = event_enabled_count.clone();
    let subscriber = registry().with(TrackingLayer {
        enabled: true,
        event_enabled_count,
        event_enabled: true,
        on_event_count: Arc::new(Mutex::default()),
    });
    with_default(subscriber, || {
        tracing::error!("hiya!");
    });

    assert_eq!(1, *count.lock().unwrap());
}

#[test]
fn event_enabled_not_called_when_not_enabled() {
    let event_enabled_count = Arc::new(Mutex::default());
    let count = event_enabled_count.clone();
    let subscriber = registry().with(TrackingLayer {
        enabled: false,
        event_enabled_count,
        event_enabled: true,
        on_event_count: Arc::new(Mutex::default()),
    });
    with_default(subscriber, || {
        tracing::error!("hiya!");
    });

    assert_eq!(0, *count.lock().unwrap());
}

#[test]
fn event_disabled_does_disable_event() {
    let on_event_count = Arc::new(Mutex::default());
    let count = on_event_count.clone();
    let subscriber = registry().with(TrackingLayer {
        enabled: true,
        event_enabled_count: Arc::new(Mutex::default()),
        event_enabled: false,
        on_event_count,
    });
    with_default(subscriber, || {
        tracing::error!("hiya!");
    });

    assert_eq!(0, *count.lock().unwrap());
}

#[test]
fn event_enabled_false_clears_plf_state() {
    use tracing::Level;
    use tracing_core::Interest;
    use tracing_subscriber::filter::LevelFilter;

    struct RejectInfoEventLayer;
    impl<S: Subscriber> Layer<S> for RejectInfoEventLayer {
        fn register_callsite(&self, _meta: &'static Metadata<'static>) -> Interest {
            Interest::always()
        }

        fn enabled(&self, _meta: &Metadata<'_>, _ctx: Context<'_, S>) -> bool {
            true
        }

        fn event_enabled(&self, event: &Event<'_>, _ctx: Context<'_, S>) -> bool {
            *event.metadata().level() != Level::INFO
        }
    }

    struct RecordingLayer(Arc<Mutex<Vec<&'static str>>>);
    impl<S: Subscriber> Layer<S> for RecordingLayer {
        fn on_event(&self, event: &Event<'_>, _ctx: Context<'_, S>) {
            self.0
                .lock()
                .unwrap()
                .push(event.metadata().level().as_str());
        }
    }

    let seen = Arc::new(Mutex::new(Vec::new()));
    let subscriber = registry()
        .with(RecordingLayer(seen.clone()).with_filter(LevelFilter::WARN))
        .with(RejectInfoEventLayer);

    with_default(subscriber, || {
        tracing::info!("rejected by outer event_enabled");
        tracing::error!("must be recorded");
    });

    assert_eq!(*seen.lock().unwrap(), vec!["ERROR"]);

    // Also verify when the rejecting layer is inner to the filtered layer,
    // and when composed via `Layer::and_then`.
    let seen_rev = Arc::new(Mutex::new(Vec::new()));
    let subscriber_rev = registry()
        .with(RejectInfoEventLayer)
        .with(RecordingLayer(seen_rev.clone()).with_filter(LevelFilter::WARN));

    with_default(subscriber_rev, || {
        tracing::info!("rejected by inner event_enabled");
        tracing::error!("must be recorded");
    });

    assert_eq!(*seen_rev.lock().unwrap(), vec!["ERROR"]);

    let seen_and_then = Arc::new(Mutex::new(Vec::new()));
    let subscriber_and_then = registry().with(
        RecordingLayer(seen_and_then.clone())
            .with_filter(LevelFilter::WARN)
            .and_then(RejectInfoEventLayer),
    );

    with_default(subscriber_and_then, || {
        tracing::info!("rejected by composed and_then event_enabled");
        tracing::error!("must be recorded");
    });

    assert_eq!(*seen_and_then.lock().unwrap(), vec!["ERROR"]);

    // Reverse `and_then` order + subsequent `Interest::sometimes()` event
    // (exercises `FilterState::set`'s `in_filter_pass == 0` invariant in debug).
    let seen_rev_and_then = Arc::new(Mutex::new(Vec::new()));
    let subscriber_rev_and_then = registry().with(RejectInfoEventLayer.and_then(
        RecordingLayer(seen_rev_and_then.clone()).with_filter(
            tracing_subscriber::filter::filter_fn(|meta| *meta.level() <= Level::WARN),
        ),
    ));

    with_default(subscriber_rev_and_then, || {
        tracing::info!("rejected by outer and_then event_enabled");
        tracing::warn!("sometimes-interested event must be recorded");
        tracing::error!("always-interested event must be recorded");
    });

    assert_eq!(*seen_rev_and_then.lock().unwrap(), vec!["WARN", "ERROR"]);

    // `Vec<Box<dyn Layer>>` mixing a filtered layer and a rejecting layer.
    let seen_vec = Arc::new(Mutex::new(Vec::new()));
    let layers: Vec<Box<dyn Layer<_> + Send + Sync>> = vec![
        Box::new(RecordingLayer(seen_vec.clone()).with_filter(LevelFilter::WARN)),
        Box::new(RejectInfoEventLayer),
    ];
    let subscriber_vec = registry().with(layers);

    with_default(subscriber_vec, || {
        tracing::info!("rejected inside Vec<Box<dyn Layer>>");
        tracing::error!("must be recorded after Vec rejection");
    });

    assert_eq!(*seen_vec.lock().unwrap(), vec!["ERROR"]);

    // Plain `Registry` with all 64 `Filtered` layers rejecting in `Filter::event_enabled`
    // (`self.layer.event_enabled` returns `true`, `self.inner.event_enabled` returns `false`).
    struct RejectInfoPerLayerFilter;
    impl<S> tracing_subscriber::layer::Filter<S> for RejectInfoPerLayerFilter {
        fn enabled(&self, _meta: &Metadata<'_>, _cx: &Context<'_, S>) -> bool {
            true
        }

        fn callsite_enabled(&self, meta: &'static Metadata<'static>) -> Interest {
            if *meta.level() == Level::ERROR {
                Interest::always()
            } else {
                Interest::sometimes()
            }
        }

        fn event_enabled(&self, event: &Event<'_>, _cx: &Context<'_, S>) -> bool {
            *event.metadata().level() != Level::INFO
        }
    }

    let seen_64 = Arc::new(Mutex::new(Vec::new()));
    let layers_64: Vec<Box<dyn Layer<_> + Send + Sync>> = (0..64)
        .map(|_| {
            Box::new(RecordingLayer(seen_64.clone()).with_filter(RejectInfoPerLayerFilter))
                as Box<dyn Layer<_> + Send + Sync>
        })
        .collect();
    let subscriber_64 = registry().with(layers_64);

    with_default(subscriber_64, || {
        tracing::info!("rejected by all 64 per-layer filters in event_enabled");
        tracing::warn!("subsequent sometimes event must not panic or drop");
        tracing::error!("subsequent always event must not be silently dropped");
    });

    assert_eq!(seen_64.lock().unwrap().len(), 128);
}

#![cfg(feature = "std")]

use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};

use tracing::{span, subscriber::with_default, Event, Metadata, Subscriber};
use tracing_subscriber::{layer::Context, prelude::*, Layer};

/// A subscriber that returns a new ID from `clone_span`, which layers have to be
/// told about through `on_id_change`.
struct NewIdOnClone;

impl Subscriber for NewIdOnClone {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, _: &span::Attributes<'_>) -> span::Id {
        span::Id::from_u64(1)
    }
    fn clone_span(&self, id: &span::Id) -> span::Id {
        span::Id::from_u64(id.into_u64() + 1)
    }
    fn record(&self, _: &span::Id, _: &span::Record<'_>) {}
    fn record_follows_from(&self, _: &span::Id, _: &span::Id) {}
    fn event(&self, _: &Event<'_>) {}
    fn enter(&self, _: &span::Id) {}
    fn exit(&self, _: &span::Id) {}
}

#[derive(Clone, Default)]
struct CountIdChanges(Arc<AtomicUsize>);

impl<S: Subscriber> Layer<S> for CountIdChanges {
    fn on_id_change(&self, _: &span::Id, _: &span::Id, _: Context<'_, S>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn vec_forwards_on_id_change() {
    let counter = CountIdChanges::default();
    let layers = vec![counter.clone(), counter.clone()];

    with_default(NewIdOnClone.with(layers), || {
        let span = tracing::info_span!("span");
        let _clone = span.clone();
    });

    assert_eq!(counter.0.load(Ordering::SeqCst), 2);
}

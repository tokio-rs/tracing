#![cfg(feature = "std")]
mod common;

use common::*;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use tracing_core::{
    dispatcher::*,
    metadata::Metadata,
    span,
    subscriber::{NoSubscriber, Subscriber},
    Event,
};

struct TestSubscriberC;

impl Subscriber for TestSubscriberC {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, _: &span::Attributes<'_>) -> span::Id {
        span::Id::from_u64(1)
    }
    fn record(&self, _: &span::Id, _: &span::Record<'_>) {}
    fn record_follows_from(&self, _: &span::Id, _: &span::Id) {}
    fn event(&self, _: &Event<'_>) {}
    fn enter(&self, _: &span::Id) {}
    fn exit(&self, _: &span::Id) {}
}

struct DropTrackingSubscriber(Arc<AtomicBool>);

impl Drop for DropTrackingSubscriber {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

impl Subscriber for DropTrackingSubscriber {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, _: &span::Attributes<'_>) -> span::Id {
        span::Id::from_u64(1)
    }
    fn record(&self, _: &span::Id, _: &span::Record<'_>) {}
    fn record_follows_from(&self, _: &span::Id, _: &span::Id) {}
    fn event(&self, _: &Event<'_>) {}
    fn enter(&self, _: &span::Id) {}
    fn exit(&self, _: &span::Id) {}
}

#[test]
fn out_of_order_drop_two_guards() {
    let g1 = set_default(&Dispatch::new(TestSubscriberA));
    get_default(|current| {
        assert!(
            current.is::<TestSubscriberA>(),
            "expected TestSubscriberA after setting g1"
        );
    });

    let g2 = set_default(&Dispatch::new(TestSubscriberB));
    get_default(|current| {
        assert!(
            current.is::<TestSubscriberB>(),
            "expected TestSubscriberB after setting g2"
        );
    });

    drop(g1);
    get_default(|current| {
        assert!(
            current.is::<TestSubscriberB>(),
            "expected TestSubscriberB to remain active after dropping g1"
        );
    });

    drop(g2);
    get_default(|current| {
        assert!(
            current.is::<NoSubscriber>(),
            "expected NoSubscriber after dropping g2"
        );
    });
}

#[test]
fn drop_middle_of_three_guards() {
    let g1 = set_default(&Dispatch::new(TestSubscriberA));
    let g2 = set_default(&Dispatch::new(TestSubscriberB));
    let g3 = set_default(&Dispatch::new(TestSubscriberC));

    get_default(|current| {
        assert!(
            current.is::<TestSubscriberC>(),
            "expected TestSubscriberC after setting g3"
        );
    });

    drop(g2);
    get_default(|current| {
        assert!(
            current.is::<TestSubscriberC>(),
            "expected TestSubscriberC to remain active after dropping g2"
        );
    });

    drop(g3);
    get_default(|current| {
        assert!(
            current.is::<TestSubscriberA>(),
            "expected TestSubscriberA after dropping g3"
        );
    });

    drop(g1);
    get_default(|current| {
        assert!(
            current.is::<NoSubscriber>(),
            "expected NoSubscriber after dropping g1"
        );
    });
}

#[test]
fn normal_lifo_drop_order() {
    let g1 = set_default(&Dispatch::new(TestSubscriberA));
    let g2 = set_default(&Dispatch::new(TestSubscriberB));

    get_default(|current| {
        assert!(
            current.is::<TestSubscriberB>(),
            "expected TestSubscriberB after setting g2"
        );
    });

    drop(g2);
    get_default(|current| {
        assert!(
            current.is::<TestSubscriberA>(),
            "expected TestSubscriberA after dropping g2"
        );
    });

    drop(g1);
    get_default(|current| {
        assert!(
            current.is::<NoSubscriber>(),
            "expected NoSubscriber after dropping g1"
        );
    });
}

#[test]
fn cross_thread_drop_guard() {
    let g1 = set_default(&Dispatch::new(TestSubscriberA));
    let g2 = set_default(&Dispatch::new(TestSubscriberB));
    let g3 = set_default(&Dispatch::new(TestSubscriberC));

    get_default(|current| {
        assert!(
            current.is::<TestSubscriberC>(),
            "expected TestSubscriberC after setting g3"
        );
    });

    std::thread::spawn(move || {
        drop(g3);
    })
    .join()
    .expect("spawned thread panicked");

    drop(g2);
    get_default(|current| {
        assert!(
            current.is::<TestSubscriberA>(),
            "expected TestSubscriberA after dropping g3 on another thread and g2 on this thread"
        );
    });

    drop(g1);
    get_default(|current| {
        assert!(
            current.is::<NoSubscriber>(),
            "expected NoSubscriber after dropping g1"
        );
    });
}

#[test]
fn cross_thread_drop_cleans_up_on_local_guard_drop() {
    let g2_dropped = Arc::new(AtomicBool::new(false));

    let g1 = set_default(&Dispatch::new(TestSubscriberA));
    let g2 = set_default(&Dispatch::new(DropTrackingSubscriber(g2_dropped.clone())));

    std::thread::spawn(move || {
        drop(g2);
    })
    .join()
    .expect("spawned thread panicked");

    // Drop g1 locally without any intervening `get_default` call.
    drop(g1);

    assert!(
        g2_dropped.load(Ordering::SeqCst),
        "expected g2's subscriber to be dropped when g1 is dropped"
    );

    get_default(|current| {
        assert!(
            current.is::<NoSubscriber>(),
            "expected NoSubscriber after dropping g1 and g2"
        );
    });
}

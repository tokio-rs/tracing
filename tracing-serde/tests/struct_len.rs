//! Formats such as MessagePack write the length of a struct before its fields,
//! so the length declared by `tracing-serde` has to match what it writes.

use std::sync::{Arc, Mutex};

use serde::Serialize;
use serde_json::Value;
use tracing::{field::Empty, span, subscriber::Interest, Event, Metadata, Subscriber};
use tracing_serde::AsSerde;

#[derive(Default, Clone)]
struct Capture(Arc<Mutex<Vec<Value>>>);

impl Capture {
    fn push(&self, value: impl Serialize) {
        let bytes = rmp_serde::to_vec_named(&value).expect("should serialize");
        let mut rest = bytes.as_slice();
        let decoded = rmp_serde::from_read(&mut rest).expect("should deserialize");
        assert!(
            rest.is_empty(),
            "bytes left after the declared fields: {}",
            decoded
        );
        self.0.lock().unwrap().push(decoded);
    }

    fn take(&self) -> Value {
        self.0.lock().unwrap().pop().expect("nothing was captured")
    }
}

impl Subscriber for Capture {
    fn register_callsite(&self, _: &'static Metadata<'static>) -> Interest {
        Interest::always()
    }
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, attrs: &span::Attributes<'_>) -> span::Id {
        self.push(attrs.as_serde());
        span::Id::from_u64(1)
    }
    fn record(&self, _: &span::Id, _: &span::Record<'_>) {}
    fn record_follows_from(&self, _: &span::Id, _: &span::Id) {}
    fn event(&self, event: &Event<'_>) {
        self.push(event.as_serde());
    }
    fn enter(&self, _: &span::Id) {}
    fn exit(&self, _: &span::Id) {}
}

#[test]
fn event_with_fields() {
    let capture = Capture::default();
    tracing::subscriber::with_default(capture.clone(), || {
        tracing::info!(a = 1, b = "two", unset = Empty, "hello");
    });

    let event = capture.take();
    assert_eq!(event.as_object().unwrap().len(), 4, "{}", event);
    assert_eq!(event["a"], 1);
    assert_eq!(event["b"], "two");
    assert_eq!(event["message"], "hello");
}

#[test]
fn span_attributes_with_fields() {
    let capture = Capture::default();
    tracing::subscriber::with_default(capture.clone(), || {
        let _span = tracing::info_span!("span", a = 1, unset = Empty);
    });

    let attrs = capture.take();
    assert_eq!(attrs.as_object().unwrap().len(), 4, "{}", attrs);
    assert_eq!(attrs["a"], 1);
}

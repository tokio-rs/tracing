#![cfg(feature = "fmt")]

use tracing::{field, subscriber::with_default, Span};
use tracing_subscriber::{
    filter::LevelFilter,
    fmt::{self, format::DefaultFields, FormattedFields},
    layer::{Layer, SubscriberExt},
    registry::{LookupSpan, Registry},
    reload,
};

fn fields(span: &Span) -> String {
    span.with_subscriber(|(id, dispatch)| {
        let registry = dispatch.downcast_ref::<Registry>().unwrap();
        let span = registry.span(id).unwrap();
        let extensions = span.extensions();
        extensions
            .get::<FormattedFields<DefaultFields>>()
            .unwrap()
            .fields
            .clone()
    })
    .unwrap()
}

#[test]
fn shared_fields_are_recorded_once_per_call() {
    let subscriber = Registry::default()
        .with(fmt::layer().with_filter(LevelFilter::OFF))
        .with(fmt::layer().with_ansi(false))
        .with(fmt::layer().with_ansi(false));
    with_default(subscriber, || {
        let span = tracing::info_span!("request", id = 1, status = field::Empty);
        span.record("status", 200);
        assert_eq!(fields(&span), "id=1 status=200");
        span.record("status", 200);
        span.record("status", 201);
        assert_eq!(fields(&span), "id=1 status=200 status=200 status=201");
    });
}

#[test]
fn new_layers_record_once_on_a_span_without_formatted_fields() {
    let (layer, handle) = reload::Layer::new(vec![LevelFilter::INFO.boxed()]);
    with_default(Registry::default().with(layer), || {
        let span = tracing::info_span!("request", id = 1, status = field::Empty);
        handle
            .reload(vec![
                fmt::layer().with_ansi(false).boxed(),
                fmt::layer().with_ansi(false).boxed(),
            ])
            .unwrap();
        span.record("status", 200);
        assert_eq!(fields(&span), "status=200");
    });
}

#[test]
fn can_record_after_detaching_a_layer() {
    let (layer, handle) = reload::Layer::new(vec![fmt::layer().with_ansi(false)]);
    with_default(Registry::default().with(layer), || {
        let span = tracing::info_span!("request", id = 1, status = field::Empty);
        let mut detached = None;
        handle
            .modify(|layers| {
                detached = layers.pop();
                layers.push(fmt::layer().with_ansi(false));
            })
            .unwrap();
        span.record("status", 200);
        assert_eq!(fields(&span), "id=1 status=200");
        assert!(detached.is_some());
    });
}

#[test]
fn forwarding_the_same_record_updates_both_subscribers() {
    struct Forward(Span);

    impl<S: tracing::Subscriber> Layer<S> for Forward {
        fn on_record(
            &self,
            _: &tracing::span::Id,
            values: &tracing::span::Record<'_>,
            _: tracing_subscriber::layer::Context<'_, S>,
        ) {
            self.0.with_subscriber(|(id, dispatch)| {
                dispatch.record(id, values);
                dispatch.record(id, values);
            });
        }
    }

    let other = with_default(
        Registry::default().with(fmt::layer().with_ansi(false)),
        || tracing::info_span!("other", status = field::Empty),
    );
    let subscriber = Registry::default()
        .with(fmt::layer().with_ansi(false))
        .with(Forward(other.clone()))
        .with(fmt::layer().with_ansi(false));
    with_default(subscriber, || {
        let span = tracing::info_span!("request", status = field::Empty);
        span.record("status", 200);
        assert_eq!(fields(&span), "status=200");
        assert_eq!(fields(&other), "status=200 status=200");
    });
}

#[test]
fn nested_record_calls_on_the_same_span_are_independent() {
    struct Update(std::sync::atomic::AtomicBool);

    impl<S: tracing::Subscriber> Layer<S> for Update {
        fn on_record(
            &self,
            _: &tracing::span::Id,
            _: &tracing::span::Record<'_>,
            _: tracing_subscriber::layer::Context<'_, S>,
        ) {
            if !self.0.swap(true, std::sync::atomic::Ordering::Relaxed) {
                Span::current().record("status", 201);
            }
        }
    }

    let subscriber = Registry::default()
        .with(fmt::layer().with_ansi(false))
        .with(Update(Default::default()))
        .with(fmt::layer().with_ansi(false));
    with_default(subscriber, || {
        let span = tracing::info_span!("request", status = field::Empty);
        let _entered = span.enter();
        span.record("status", 200);
        assert_eq!(fields(&span), "status=200 status=201");
    });
}

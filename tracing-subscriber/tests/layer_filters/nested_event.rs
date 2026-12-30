use tracing_mock::layer;
use tracing_subscriber::{filter::LevelFilter, prelude::*};

/// Regression test for <https://github.com/tokio-rs/tracing/issues/3709>.
///
/// Emitting an event while evaluating a field of another event must not corrupt
/// the outer event's per-layer filter state.
#[test]
fn nested_event_in_field() {
    let (unfiltered, _unfiltered_handle) = layer::mock().run_with_handle();

    let (filtered, filtered_handle) = layer::mock().only().run_with_handle();

    let _guard = tracing_subscriber::registry()
        .with(unfiltered)
        .with(filtered.with_filter(LevelFilter::DEBUG))
        .set_default();

    tracing::trace!("before");
    tracing::trace!(
        value = {
            tracing::info!("nested");
            1
        }
    );
    tracing::trace!("after");

    filtered_handle.assert_finished();
}

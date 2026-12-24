//! Track which span fields were formatted during one call to `Subscriber::record`.
use core::{any::TypeId, cell::RefCell};
use std::{thread_local, vec::Vec};
use tracing_core::span::Id;

thread_local! {
    static STATE: RefCell<State> = const { RefCell::new(State {
        forwarding: false,
        start: None,
        formatted: Vec::new(),
    }) };
}

struct State {
    forwarding: bool,
    start: Option<usize>,
    formatted: Vec<(u64, TypeId)>,
}

pub(crate) struct Guard {
    previous: Option<usize>,
}

// Share a scope while descending through nested Layered subscribers. A record
// emitted from a layer callback starts a new scope, even for the same span.
pub(crate) fn enter() -> Option<Guard> {
    STATE
        .try_with(|cell| {
            let mut state = cell.borrow_mut();
            if state.forwarding {
                return None;
            }
            state.forwarding = true;
            let start = state.formatted.len();
            let previous = state.start.replace(start);
            Some(Guard { previous })
        })
        .ok()
        .flatten()
}

pub(crate) fn on_layer() {
    let _ = STATE.try_with(|cell| cell.borrow_mut().forwarding = false);
}

impl Drop for Guard {
    fn drop(&mut self) {
        let _ = STATE.try_with(|cell| {
            let mut state = cell.borrow_mut();
            if let Some(start) = state.start {
                state.formatted.truncate(start);
            }
            state.start = self.previous;
            state.forwarding = false;
        });
    }
}

pub(crate) fn was_formatted<N: 'static>(id: &Id) -> bool {
    STATE
        .try_with(|cell| {
            let state = cell.borrow();
            let Some(start) = state.start else {
                return false;
            };
            state.formatted[start..].contains(&(id.into_u64(), TypeId::of::<N>()))
        })
        .unwrap_or(false)
}

pub(crate) fn mark_formatted<N: 'static>(id: &Id) {
    let _ = STATE.try_with(|cell| {
        let mut state = cell.borrow_mut();
        if state.start.is_some() {
            state.formatted.push((id.into_u64(), TypeId::of::<N>()));
        }
    });
}

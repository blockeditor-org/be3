use std::time::Instant;

use be_sdk::TimedInput;
use beui_runner::{Incoming, Place};

pub(crate) fn translate(event: &TimedInput) -> Incoming {
    Incoming::logical(event.input.clone()).at(time(event))
}

pub(crate) fn time(event: &TimedInput) -> Option<Instant> {
    event.time_micros.and_then(be_sdk::instant_at)
}

/// `incoming` as the input of what it is over alone.
pub(crate) fn only_over(incoming: Incoming, place: Place) -> Incoming {
    let Incoming::Input {
        input, units, at, ..
    } = incoming
    else {
        return incoming;
    };
    match place {
        Place::Window(window, pos) => Incoming::new(units, input.moved_to(pos)).in_window(window),
        Place::Layer(layer, pos) => Incoming::layer(layer, input.moved_to(pos)),
    }
    .at(at)
}

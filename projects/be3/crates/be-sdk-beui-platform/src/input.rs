use std::time::Instant;

use be_sdk::TimedInput;
use beui_runner::{Incoming, Place};
use beui_types::Input;

pub(crate) fn translate(event: &TimedInput) -> Incoming {
    Incoming::logical(event.input.clone()).at(time(event))
}

pub(crate) fn time(event: &TimedInput) -> Option<Instant> {
    event.time_micros.and_then(be_sdk::instant_at)
}

/// `incoming` as the input of what it is over alone.
pub(crate) fn only_over(incoming: Incoming, place: Place) -> Incoming {
    let Incoming::Input {
        mut input,
        units,
        at,
        ..
    } = incoming
    else {
        return incoming;
    };
    let (Place::Window(_, to) | Place::Layer(_, to)) = place;
    if let Input::PointerMoved(pos)
    | Input::PointerRested(pos)
    | Input::PointerButton { pos, .. }
    | Input::Touch { pos, .. }
    | Input::Pen { pos, .. } = &mut input
    {
        *pos = to;
    }
    match place {
        Place::Window(window, _) => Incoming::new(units, input).in_window(window),
        Place::Layer(layer, _) => Incoming::layer(layer, input),
    }
    .at(at)
}

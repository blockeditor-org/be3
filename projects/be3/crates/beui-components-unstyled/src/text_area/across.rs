//! A finger dragged along a one-line field, which scrolls its text where there is more than fits.

use std::cell::Cell;

use beui_view::reactive::*;
use beui_view::types::{Direction, DragGesture, PointerInput, Vec2};

use super::Context;
use crate::fling::Fling;
use crate::gestures;

#[derive(Clone, Copy)]
pub(super) struct Across {
    /// What the field hears of the pointers it does not own, its own finger's once that drags.
    pub pointer: Callback<PointerInput, bool>,
    /// What the text does as the finger lifts, which the next one stops.
    pub coast: Animation,
}

/// What scrolls `cx`'s text under a finger. A finger on a caret's handle moves that instead, and
/// one dragged on past the end of the text goes to what is around the field.
pub(super) fn across(cx: Context) -> Across {
    let fling = store(Cell::new(None::<Fling>));
    let move_by = move |delta: f32| {
        let before = cx.shift.get_untracked();
        cx.shift_to(before + delta);
        cx.shift.get_untracked() != before
    };
    let coast = create_animation(
        move |frame| {
            let Some(mut going) = fling.value().take() else {
                return false;
            };
            let moved = move_by(going.advance(frame.delta.as_secs_f32()));
            fling.value().set(Some(going));
            !going.done() && (moved || frame.delta.is_zero())
        },
        move || fling.value().set(None),
    );
    let preferences = use_preferences();
    let drag = gestures::chaining_scroll_drag(
        Some(Direction::Horizontal),
        move |movement: Vec2| {
            let shift = cx.shift.get_untracked();
            match movement.x > 0.0 {
                true => shift <= 0.0,
                false => shift >= cx.most_shift(),
            }
        },
        move |gesture: DragGesture| {
            move_by(-gesture.delta.x);
            if gesture.ended && preferences.with_untracked(|held| held.motion.animates()) {
                fling.value().set(Fling::new(-gesture.velocity.x));
                coast.start();
            }
        },
    );
    let pointer = Callback::new(move |input: PointerInput| {
        cx.single_line && cx.most_shift() > 0.0 && cx.state.grab().is_none() && drag.call(input)
    });
    Across { pointer, coast }
}

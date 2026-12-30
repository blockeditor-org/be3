use super::*;
use crate::{Modifiers, PointerButton, Pos2, ScrollDelta, Vec2};

fn input(event: impl Into<TimedInput>) -> InputBatch {
    batch(vec![event.into()], false)
}

/// The batches that wait once `incoming` joined them.
fn queue(batches: &mut Vec<InputBatch>, incoming: InputBatch) {
    let mut waiting = batches.drain(..).map(AppInput::Batch).collect();
    AppInput::queue(&mut waiting, AppInput::Batch(incoming));
    batches.extend(waiting.into_iter().map(|input| match input {
        AppInput::Batch(batch) => batch,
        other => panic!("{other:?} was never queued"),
    }));
}

fn timed(input: Input, time_micros: u64) -> TimedInput {
    TimedInput {
        input,
        time_micros: Some(time_micros),
        over: None,
    }
}

fn batch(events: Vec<TimedInput>, every_sample: bool) -> InputBatch {
    InputBatch {
        screen: crate::ScreenId(7),
        events,
        every_sample,
        dismissed: Vec::new(),
    }
}

fn pen(x: f32, time_micros: u64) -> TimedInput {
    timed(
        Input::Pen {
            phase: crate::PenPhase::Move,
            pos: crate::Pos2::new(x, 0.0),
            pen: crate::Pen {
                pressure: 0.5,
                ..crate::Pen::default()
            },
        },
        time_micros,
    )
}

mod a_command_waits_in_its_place_among_what_was_typed;
mod a_dismissal_never_merges_into_the_batch_before_it;
mod a_drag_that_hangs_takes_the_place_of_where_it_hung_before;
mod coalesced_zoom_gestures_multiply;
mod every_sample_of_a_backed_up_stroke_is_kept;
mod input_merged_while_queued_keeps_its_order;
mod superseded_events_are_coalesced;
mod touch_moves_are_coalesced;

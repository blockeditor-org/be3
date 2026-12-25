use super::*;

use beui_types::{TouchPhase, WindowId};

/// A platform names the window each place is in: a finger that carries something out of the window
/// it touched is told where it is in the one it is over, and is lifted there.
#[test]
fn a_finger_moved_over_another_window_is_placed_in_that_window() {
    let now = Instant::now();
    let (pressed, other) = (WindowId::next(), WindowId::next());
    let id = TouchId {
        device: 0,
        finger: 1,
    };
    let touch = |phase: TouchPhase, x: f32| Event::Touch {
        id,
        phase,
        pos: Pos2::new(x, 30.0),
        force: None,
    };
    let mut input = InputState::default();
    let mut heard = Vec::new();
    for events in [
        vec![
            Event::PointerWindow(pressed),
            touch(TouchPhase::Start, 40.0),
        ],
        vec![Event::PointerWindow(other), touch(TouchPhase::Move, 200.0)],
        vec![touch(TouchPhase::End, 210.0)],
    ] {
        input.begin_frame(events, now);
        let events = input.pointer_events.iter();
        heard.extend(events.map(|event| (event.window, event.pos.x)));
    }
    assert_eq!(heard, [(pressed, 40.0), (other, 200.0), (other, 210.0)]);
}

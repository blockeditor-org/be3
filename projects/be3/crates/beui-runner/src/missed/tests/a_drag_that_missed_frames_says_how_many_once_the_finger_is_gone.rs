use beui_types::pos2;

use super::*;

/// A finger held still is owed no frame, and the glide it lets go is counted with its drag.
#[test]
fn a_drag_that_missed_frames_says_how_many_once_the_finger_is_gone() {
    let refresh = Duration::from_micros(8_333);
    let start = Instant::now();
    let mut missed = Missed::default();
    let mut frame = |at: u32, touch: Option<(TouchPhase, u32)>, moves| {
        let touch = touch.map(|(phase, at)| {
            Incoming::points(Input::Touch {
                id: TouchId {
                    device: 0,
                    finger: 1,
                },
                phase,
                pos: pos2(0.0, 0.0),
                force: None,
            })
            .at(Some(start + refresh * at))
        });
        missed.takes(touch.as_slice());
        missed
            .frame(start + refresh * at, Duration::ZERO, refresh, moves)
            .1
    };
    let mut drag = |start: u32, late: u32| {
        assert_eq!(frame(start, Some((TouchPhase::Start, start)), false), None);
        assert_eq!(
            frame(start + 1, Some((TouchPhase::Move, start)), false),
            None
        );
        let rested = start + 50;
        assert_eq!(
            frame(rested + late, Some((TouchPhase::Move, rested - 1)), false),
            None
        );
        let up = rested + late + 1;
        assert_eq!(frame(up, Some((TouchPhase::End, up)), true), None);
        frame(up + 1, None, false)
    };
    assert_eq!(drag(0, 0), None, "a smooth one says nothing");
    assert_eq!(
        drag(100, 2).as_deref(),
        Some(
            "beui: 5 frames one after another missed 2 refreshes at 120 Hz, the longest took 0.0 ms"
        )
    );
}

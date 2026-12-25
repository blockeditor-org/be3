use super::*;
use beui::{TouchId, TouchPhase};

/// As the lock screen or a dialog opens over the window it is on.
#[test]
fn a_cancelled_laser_lets_go_of_what_it_pressed() {
    let at = Pos2::new(10.0, 10.0);
    let landed = Input::Touch {
        id: TouchId {
            device: beui_types::input::CONTROLLER_TOUCH_DEVICE,
            finger: 0,
        },
        phase: TouchPhase::Start,
        pos: at,
        force: None,
    };
    let inputs = vec![landed.clone(), Input::PointersCancelled];
    assert_eq!(
        heard(&mut Content::default(), inputs),
        [
            Act::Laser(at, Laser::Press(PointerButton::Primary)),
            Act::Laser(at, Laser::Release(PointerButton::Primary)),
        ]
    );

    let inputs = [landed, Input::PointersCancelled].map(|input| (input, Instant::now()));
    assert_eq!(
        Content::default().heard(inputs, |_| false),
        [],
        "one landing where none is taken (a popup) presses nothing"
    );
}

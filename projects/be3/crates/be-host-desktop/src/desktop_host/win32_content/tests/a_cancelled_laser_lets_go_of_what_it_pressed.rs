use super::*;
use beui::{Input, TouchId, TouchPhase, WindowId};

/// As the lock screen or a dialog opens over the window it is on.
#[test]
fn a_cancelled_laser_lets_go_of_what_it_pressed() {
    let heard = Recorded::default();
    let (press, held) = (RefCell::default(), RefCell::default());
    let mut catch = beui::Catch::default();
    let landed = Input::Touch {
        id: TouchId {
            device: beui_types::input::CONTROLLER_TOUCH_DEVICE,
            finger: 0,
        },
        phase: TouchPhase::Start,
        pos: Pos2::new(10.0, 10.0),
        force: None,
    };
    let now = Context::new(SkrifaFonts::default()).clock().now();
    let inputs = [(landed, now), (Input::PointersCancelled, now)];
    let forwarded = catch.caught(inputs, WindowId::MAIN, SIZE);
    route(&press, &held, &forwarded, &heard, true);
    assert_eq!(
        heard.0.take(),
        [
            Heard::Laser(Laser::Press(PointerButton::Primary)),
            Heard::Laser(Laser::Release(PointerButton::Primary)),
        ]
    );
}

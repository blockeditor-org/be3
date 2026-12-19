use be_lib_ui_types::input::{Input, Pen, PenPhase, TouchId, TouchPhase};

use super::*;

#[test]
fn a_move_follows_only_the_pointer_that_pressed_the_window() {
    // A finger presses the window and its app asks to move it: that finger's moves follow it,
    // while the mouse's and another finger's do not. What comes from no pointer (the keyboard
    // leaving) ends it whatever pressed it.
    let finger = TouchId {
        device: 1,
        finger: 1,
    };
    let touch = |id: TouchId| Input::Touch {
        id,
        phase: TouchPhase::Move,
        pos: pos2(60.0, 60.0),
        force: None,
    };
    let mut windows = Vec::new();
    let _ = hear(
        &mut windows,
        &[main_screen(true)],
        vec![open(7, 1, pos2(40.0, 30.0))],
        None,
        Pos2::ZERO,
    );
    let pressed = press(
        &mut windows,
        ScreenId::opened(1),
        pos2(50.0, 35.0),
        Pointer::of(&Input::Touch {
            id: finger,
            phase: TouchPhase::Start,
            pos: pos2(50.0, 35.0),
            force: None,
        }),
    );
    let (_, held) = hear(
        &mut windows,
        &[main_screen(true)],
        vec![WindowRequest::BeginMove(ViewId(7))],
        pressed,
        pos2(50.0, 35.0),
    );
    let held = held.expect("the move begins");
    assert!(held.follows(&touch(finger)));
    assert!(!held.follows(&touch(TouchId {
        device: 1,
        finger: 2,
    })));
    assert!(!held.follows(&Input::PointerMoved(pos2(60.0, 60.0))));
    assert!(!held.follows(&Input::Pen {
        phase: PenPhase::Move,
        pos: pos2(60.0, 60.0),
        pen: Pen {
            pressure: 0.5,
            tilt: vec2(0.0, 0.0),
            eraser: false,
        },
    }));
    assert!(held.follows(&Input::Focus(false)));
}

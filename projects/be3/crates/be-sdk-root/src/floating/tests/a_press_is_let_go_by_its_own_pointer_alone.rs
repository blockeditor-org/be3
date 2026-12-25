use be_lib_ui_types::PointerButton;
use be_lib_ui_types::input::{Input, Pen, PenPhase, TouchId, TouchPhase};

use super::*;

/// A window's app asks to move it once it heard of the press, by when the pointer may have let go:
/// the press knows where, and the window goes no further. The window losing the keyboard or the
/// pointer, or another pointer letting go, says nothing of the one that pressed.
#[test]
fn a_press_is_let_go_by_its_own_pointer_alone() {
    let touch = |finger: u64, phase: TouchPhase| Input::Touch {
        id: TouchId { device: 1, finger },
        phase,
        pos: pos2(50.0, 35.0),
        force: None,
    };
    let pen = |phase: PenPhase| Input::Pen {
        phase,
        pos: pos2(50.0, 35.0),
        pen: Pen {
            pressure: 0.5,
            tilt: vec2(0.0, 0.0),
            eraser: false,
        },
    };
    let mouse = |pressed: bool| Input::PointerButton {
        pos: pos2(50.0, 35.0),
        button: PointerButton::Primary,
        pressed,
    };
    let primary = PointerButton::Primary;
    let ways = [
        (mouse(true), mouse(false)),
        (touch(1, TouchPhase::Start), touch(1, TouchPhase::End)),
        (pen(PenPhase::Down(primary)), pen(PenPhase::Up(primary))),
    ];
    for (index, (down, up)) in ways.iter().enumerate() {
        let mut windows = Vec::new();
        let _ = hear(
            &mut windows,
            &[main_screen(true)],
            vec![open(7, 1, pos2(40.0, 30.0))],
            None,
            Pos2::ZERO,
        );
        let mut pressed = press(
            &mut windows,
            ScreenId::opened(1),
            pos2(50.0, 35.0),
            Pointer::of(down),
        )
        .expect("the window is pressed");
        let others = ways.iter().enumerate().filter(|(other, _)| *other != index);
        for other in others
            .map(|(_, (_, up))| up.clone())
            .chain([touch(2, TouchPhase::End), Input::Focus(false)])
            .chain([Input::PointerLeft])
        {
            pressed.release(&other, pos2(1.0, 1.0));
            assert_eq!(pressed.released(), None, "{other:?} after {down:?}");
        }
        pressed.release(up, pos2(60.0, 45.0));
        assert_eq!(pressed.released(), Some(pos2(60.0, 45.0)), "{up:?}");
    }
}

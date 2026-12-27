use super::*;

const STRIP: f32 = 40.0;

fn touch(finger: u64, phase: TouchPhase, y: f32) -> Input {
    Input::Touch {
        id: be_lib_ui_types::TouchId { device: 0, finger },
        phase,
        pos: beui::pos2(5.0, y),
        force: None,
    }
}

fn button(y: f32, pressed: bool) -> Input {
    Input::PointerButton {
        pos: beui::pos2(5.0, y),
        button: PointerButton::Primary,
        pressed,
    }
}

#[test]
fn what_begins_in_the_strip_is_the_strips_until_it_is_let_go() {
    let mut routes = Routes::default();
    let mut to = |input| routes.route(WindowId::MAIN, &input, STRIP, false);
    // Two fingers at once: each stays with who it began at, wherever it goes.
    assert_eq!(to(touch(1, TouchPhase::Start, 10.0)), To::Reports);
    assert_eq!(to(touch(2, TouchPhase::Start, 50.0)), To::Root);
    assert_eq!(to(touch(1, TouchPhase::Move, 90.0)), To::Reports);
    assert_eq!(to(touch(2, TouchPhase::Move, 10.0)), To::Root);
    assert_eq!(to(touch(1, TouchPhase::End, 90.0)), To::Reports);
    assert_eq!(to(touch(2, TouchPhase::End, 10.0)), To::Root);
    // A pointer that crosses leaves the other, but not while a button is held.
    let moved = |y| Input::PointerMoved(beui::pos2(5.0, y));
    assert_eq!(to(moved(50.0)), To::Root);
    assert_eq!(to(moved(10.0)), To::Crossed { reports: true });
    assert_eq!(to(button(10.0, true)), To::Reports);
    assert_eq!(to(moved(50.0)), To::Reports);
    assert_eq!(to(Input::ScrollStarted), To::Reports);
    assert_eq!(to(button(50.0, false)), To::Reports);
    assert_eq!(to(moved(50.0)), To::Crossed { reports: false });
    assert_eq!(to(button(50.0, true)), To::Root);
    assert_eq!(to(moved(10.0)), To::Root);
    assert_eq!(to(button(10.0, false)), To::Root);
    assert_eq!(to(moved(10.0)), To::Crossed { reports: true });
    // Another window has no strip.
    let other = WindowId::from_raw(7);
    assert_eq!(routes.route(other, &moved(10.0), STRIP, false), To::Root);
    // Under the list the root hears nothing of its window but what holds for both, and all that is
    // of its other windows.
    routes.open = true;
    assert_eq!(
        routes.route(WindowId::MAIN, &moved(90.0), STRIP, false),
        To::Reports
    );
    assert_eq!(routes.route(other, &moved(90.0), STRIP, false), To::Root);
    let focus = |window, focused| (window, Input::Focus(focused));
    for ((window, input), to) in [
        (focus(WindowId::MAIN, false), To::Reports),
        (focus(other, true), To::Root),
        (focus(other, false), To::Root),
        (focus(WindowId::MAIN, true), To::Reports),
    ] {
        assert_eq!(routes.route(window, &input, STRIP, false), to);
    }
    assert_eq!(
        routes.route(WindowId::MAIN, &Input::PointersCancelled, STRIP, false),
        To::Both
    );
}

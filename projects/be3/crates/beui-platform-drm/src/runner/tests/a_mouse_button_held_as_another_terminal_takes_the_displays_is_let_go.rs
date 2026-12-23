use super::*;

#[test]
fn a_mouse_button_held_as_another_terminal_takes_the_displays_is_let_go() {
    let mut rig = Rig::new(vec![display(1, "A", 32), display(2, "B", 48)]);
    rig.shows(&[("A", Some(RED)), ("B", Some(GREEN))]);
    let beside = rig.matched()[1].1.expect("a window is on it");
    rig.session.deliver(RawInput::Button {
        code: 0x110,
        pressed: true,
    });
    let heard = |rig: &Rig| std::mem::take(&mut rig.asked.borrow_mut().heard);
    assert!(matches!(
        heard(&rig)[..],
        [(WindowId::MAIN, Input::PointerButton { pressed: true, .. })]
    ));

    // Its release goes to the other terminal.
    rig.session.seat_event(SessionEvent::PauseSession);
    assert_eq!(
        heard(&rig),
        [
            (WindowId::MAIN, Input::PointersCancelled),
            (beside, Input::PointersCancelled)
        ]
    );
    rig.session.seat_event(SessionEvent::ActivateSession);
    assert_eq!(heard(&rig), []);
}

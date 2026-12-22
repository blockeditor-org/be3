use super::*;

#[test]
fn a_key_held_as_another_terminal_takes_the_displays_is_let_go_once_they_are_back() {
    let mut rig = Rig::new(vec![display(1, "A", 32)]);
    rig.shows(&[("A", Some(RED))]);
    let keys = |rig: &Rig| -> Vec<bool> {
        let heard = std::mem::take(&mut rig.asked.borrow_mut().heard);
        let pressed = heard.into_iter().filter_map(|(_, input)| match input {
            Input::Key(stroke) => Some(stroke.pressed),
            _ => None,
        });
        pressed.collect()
    };

    rig.session.key(KEY_A, true);
    assert_eq!(keys(&rig), [true]);
    assert!(rig.session.repeat.is_some());

    // Its release goes to the other terminal.
    rig.session.seat_event(SessionEvent::PauseSession);
    assert!(rig.session.repeat.is_none());
    assert_eq!(keys(&rig), []);

    rig.session.seat_event(SessionEvent::ActivateSession);
    assert_eq!(keys(&rig), [false]);
    rig.session.key(KEY_A, true);
    assert_eq!(keys(&rig), [true], "it is pressed afresh");
}

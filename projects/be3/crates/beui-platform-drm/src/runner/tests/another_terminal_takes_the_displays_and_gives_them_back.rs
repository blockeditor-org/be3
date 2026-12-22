use super::*;

/// The session runs on beneath another terminal, so that it locks there too.
#[test]
fn another_terminal_takes_the_displays_and_gives_them_back() {
    let mut rig = Rig::new(vec![display(1, "A", 32)]);
    rig.shows(&[("A", Some(RED))]);
    rig.frames();

    rig.session.seat_event(SessionEvent::PauseSession);
    assert!(rig.desk.borrow().away);
    rig.fill(BLUE);
    assert_eq!(rig.frames(), []);

    assert!(!rig.session.seat.display.take_woken());
    rig.session.seat_event(SessionEvent::ActivateSession);
    assert!(
        rig.session.seat.display.take_woken(),
        "switching back to it counts as a use"
    );
    rig.shows(&[("A", Some(BLUE))]);
    assert_eq!(rig.frames(), [("A".to_owned(), BLUE)]);
}

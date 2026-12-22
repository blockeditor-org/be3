use super::*;

#[test]
fn screens_turned_off_before_another_terminal_had_them_come_back_on() {
    let mut rig = Rig::new(vec![display(1, "A", 32)]);
    rig.shows(&[("A", Some(RED))]);
    rig.session.set_blanked(true);
    rig.shows(&[("A", None)]);

    rig.session.seat_event(SessionEvent::PauseSession);
    rig.session.seat_event(SessionEvent::ActivateSession);
    assert!(rig.session.seat.display.take_woken());
    rig.shows(&[("A", Some(RED))]);
}

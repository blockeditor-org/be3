use super::*;

/// The session with a frame of blue on its way to the display `A`, beside `B`.
fn on_its_way() -> Rig {
    let mut rig = Rig::new(vec![display(1, "A", 32), display(2, "B", 48)]);
    rig.shows(&[("A", Some(RED)), ("B", Some(GREEN))]);
    rig.desk.borrow_mut().slow = Some("A".to_owned());
    rig.fill(BLUE);
    rig.shows(&[("A", Some(BLUE))]);
    assert_eq!(rig.desk.borrow().flipping.len(), 1);
    rig.frames();
    rig
}

#[test]
fn a_switch_or_an_unplug_with_a_frame_on_its_way_shows_the_next() {
    // It flips while the other terminal has the displays.
    let mut rig = on_its_way();
    rig.session.seat_event(SessionEvent::PauseSession);
    rig.desk.borrow_mut().slow = None;
    rig.fill(RED);
    assert!(rig.desk.borrow().flipping.is_empty());
    rig.session.seat_event(SessionEvent::ActivateSession);
    rig.shows(&[("A", Some(RED)), ("B", Some(GREEN))]);

    // It never does.
    let mut rig = on_its_way();
    rig.session.seat_event(SessionEvent::PauseSession);
    {
        let mut desk = rig.desk.borrow_mut();
        desk.flipping.clear();
        desk.slow = None;
    }
    rig.fill(RED);
    rig.session.seat_event(SessionEvent::ActivateSession);
    rig.shows(&[("A", Some(RED)), ("B", Some(GREEN))]);

    // Its display is unplugged first, so the other shows the main window.
    let mut rig = on_its_way();
    rig.plug(vec![display(2, "B", 48)]);
    rig.desk.borrow_mut().slow = None;
    rig.shows(&[("B", Some(BLUE))]);
    rig.fill(RED);
    rig.shows(&[("B", Some(RED))]);
}

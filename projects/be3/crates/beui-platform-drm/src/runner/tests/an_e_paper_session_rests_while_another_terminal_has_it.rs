use super::*;

#[test]
fn an_e_paper_session_rests_while_another_terminal_has_it() {
    let mut rig = Rig::on(vec![display(1, "A", 32)], Some(Panel::deaf()));
    rig.shows(&[("A", Some(RED))]);
    let hurried = |rig: &Rig| {
        let panel = rig.session.panel.as_ref().expect("it has a panel");
        panel.pace.settles_at().is_some()
    };

    // A finger that just lifted leaves the panel fast, to settle soon.
    let finger = Held::Button(1);
    let panel = rig.session.panel.as_mut().expect("it has a panel");
    let now = rig.session.clock.now().into();
    panel.pace.input(wake::Input::Press(finger), now);
    rig.session.pace_epaper();
    let panel = rig.session.panel.as_mut().expect("it has a panel");
    panel.pace.input(wake::Input::Release(finger), now);
    assert!(hurried(&rig));

    rig.session.seat_event(SessionEvent::PauseSession);
    rig.fill(BLUE);
    // It cannot be settled there, so the session comes to rest: nothing runs again for it.
    rig.run_until(|rig| rig.session.wakeup.is_none());
    assert!(hurried(&rig));

    rig.session.seat_event(SessionEvent::ActivateSession);
    rig.shows(&[("A", Some(BLUE))]);
    assert!(!hurried(&rig));
}

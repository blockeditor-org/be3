use super::*;

#[test]
fn a_display_failing_after_it_was_set_up_again_stays_dark_until_plugged_in_again() {
    let both = vec![display(1, "A", 32), display(2, "B", 48)];
    let mut rig = Rig::new(both.clone());
    let problems = Rc::<RefCell<Vec<String>>>::default();
    let heard = Rc::clone(&problems);
    let listener = move |problem| heard.borrow_mut().push(problem);
    rig.session.seat.problems.listen(listener);
    rig.shows(&[("A", Some(RED)), ("B", Some(GREEN))]);
    let lit = |rig: &Rig| std::mem::take(&mut rig.desk.borrow_mut().lit);
    let breaks = |rig: &Rig, name: Option<&str>| {
        rig.desk.borrow_mut().broken = name.map(str::to_owned);
    };
    assert_eq!(lit(&rig), ["A", "B"]);
    rig.frames();

    // It is set up again once, however often the other display shows a frame meanwhile, then the
    // person is told once.
    breaks(&rig, Some("B"));
    for color in [BLUE, RED] {
        rig.asked.borrow_mut().further = color;
        rig.fill(color);
        rig.shows(&[("A", Some(color))]);
    }
    assert_eq!(lit(&rig), ["B"]);
    assert_eq!(problems.borrow().len(), 1, "{problems:?}");
    assert!(problems.borrow()[0].starts_with("B could not show a frame"));
    assert!(!rig.frames().iter().any(|(name, _)| name == "B"));

    // Plugging any display in or out tries it again, and only it.
    breaks(&rig, None);
    rig.plug(both.clone());
    rig.shows(&[("B", Some(RED))]);
    assert_eq!(lit(&rig), ["B"]);

    // Having shown a frame, it is set up again when it next fails.
    breaks(&rig, Some("B"));
    rig.asked.borrow_mut().further = GREEN;
    rig.fill(BLUE);
    rig.run_until(|rig| !rig.desk.borrow().lit.is_empty());
    assert_eq!(lit(&rig), ["B"]);

    // Taking the displays back sets every one up, and starts over.
    rig.session.seat_event(SessionEvent::PauseSession);
    rig.plug(vec![display(2, "B", 48)]);
    assert_eq!(lit(&rig), Vec::<String>::new(), "not while away");
    breaks(&rig, None);
    rig.plug(both);
    rig.session.seat_event(SessionEvent::ActivateSession);
    assert_eq!(lit(&rig), ["A", "B"]);
    rig.shows(&[("A", Some(BLUE)), ("B", Some(GREEN))]);
}

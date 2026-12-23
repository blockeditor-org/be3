use super::*;

#[test]
fn a_screen_that_cannot_be_turned_off_is_tried_again() {
    let mut rig = Rig::new(vec![display(1, "A", 32), display(2, "B", 48)]);
    rig.shows(&[("A", Some(RED)), ("B", Some(GREEN))]);
    rig.desk.borrow_mut().stuck = Some("B".to_owned());

    rig.session.set_blanked(true);
    rig.shows(&[("A", None), ("B", Some(GREEN))]);
    assert!(
        rig.session.darken_retry.is_some(),
        "it is tried again on its own"
    );

    rig.desk.borrow_mut().stuck = None;
    rig.fill(BLUE);
    rig.shows(&[("A", None), ("B", None)]);
    rig.session.set_blanked(false);
    rig.shows(&[("A", Some(BLUE)), ("B", Some(GREEN))]);
}

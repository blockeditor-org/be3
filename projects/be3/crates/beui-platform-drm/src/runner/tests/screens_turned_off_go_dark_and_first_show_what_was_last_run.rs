use super::*;

#[test]
fn screens_turned_off_go_dark_and_first_show_what_was_last_run() {
    let mut rig = Rig::new(vec![display(1, "A", 32), display(2, "B", 48)]);
    rig.shows(&[("A", Some(RED)), ("B", Some(GREEN))]);

    rig.session.set_blanked(true);
    rig.shows(&[("A", None), ("B", None)]);
    rig.frames();
    rig.fill(BLUE);
    assert_eq!(rig.frames(), []);

    rig.session.set_blanked(false);
    rig.shows(&[("A", Some(BLUE)), ("B", Some(GREEN))]);
    assert!(!rig.frames().contains(&("A".to_owned(), RED)));
}

use super::*;

#[test]
fn a_frame_is_shown_only_where_something_changed() {
    let mut rig = Rig::new(vec![display(1, "A", 32), display(2, "B", 48)]);
    rig.shows(&[("A", Some(RED)), ("B", Some(GREEN))]);
    rig.frames();

    rig.fill(BLUE);
    rig.shows(&[("A", Some(BLUE))]);
    rig.fill(BLUE);
    assert_eq!(rig.frames(), [("A".to_owned(), BLUE)]);
}

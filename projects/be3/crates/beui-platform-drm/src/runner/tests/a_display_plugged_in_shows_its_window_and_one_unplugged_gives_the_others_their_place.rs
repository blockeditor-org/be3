use super::*;

/// The main window is on the first display, and goes to the next when that one is unplugged.
#[test]
fn a_display_plugged_in_shows_its_window_and_one_unplugged_gives_the_others_their_place() {
    let (first, second) = (display(1, "A", 32), display(2, "B", 48));
    let mut rig = Rig::new(vec![first.clone()]);
    rig.shows(&[("A", Some(RED))]);

    rig.plug(vec![first.clone(), second.clone()]);
    rig.shows(&[("A", Some(RED)), ("B", Some(GREEN))]);
    assert_eq!(rig.matched()[0], ("A".to_owned(), Some(WindowId::MAIN)));
    let beside = rig.matched()[1].1.expect("a window is on it");
    assert!(!beside.is_main());

    rig.plug(vec![second.clone()]);
    rig.shows(&[("B", Some(RED))]);
    assert_eq!(rig.matched(), [("B".to_owned(), Some(WindowId::MAIN))]);

    rig.plug(vec![first, second]);
    rig.shows(&[("A", Some(GREEN)), ("B", Some(RED))]);
}

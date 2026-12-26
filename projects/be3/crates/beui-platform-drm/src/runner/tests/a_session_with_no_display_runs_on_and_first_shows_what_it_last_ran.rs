use super::*;

/// The session locks while no display is plugged in, so the one plugged in next never shows what
/// was on the last.
#[test]
fn a_session_with_no_display_runs_on_and_first_shows_what_it_last_ran() {
    let plugged = display(1, "A", 32);
    let mut rig = Rig::new(vec![plugged.clone()]);
    rig.shows(&[("A", Some(RED))]);
    rig.frames();

    rig.plug(Vec::new());
    rig.fill(BLUE);
    assert_eq!(rig.frames(), []);

    rig.plug(vec![plugged]);
    rig.shows(&[("A", Some(BLUE))]);
    assert_eq!(rig.frames(), [("A".to_owned(), BLUE)]);
}

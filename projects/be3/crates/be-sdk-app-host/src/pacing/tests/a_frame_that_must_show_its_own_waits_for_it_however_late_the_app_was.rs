use super::*;

/// A pen's stroke, and the frames of a stopped clock.
#[test]
fn a_frame_that_must_show_its_own_waits_for_it_however_late_the_app_was() {
    let mut pacing = falls_behind(1);
    assert!(!pacing.shows_earlier(frame(4), true));
    assert!(!pacing.behind());
}

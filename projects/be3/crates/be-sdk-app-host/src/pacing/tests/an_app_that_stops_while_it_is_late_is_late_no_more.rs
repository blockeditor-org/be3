use super::*;

/// One that crashed answers nothing, so it is not taken to be late.
#[test]
fn an_app_that_stops_while_it_is_late_is_late_no_more() {
    let mut pacing = falls_behind(1);
    pacing.stopped();
    assert!(!pacing.behind() && !pacing.in_flight());
    assert!(!pacing.frame_ended(frame(4)));
}

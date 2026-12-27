use super::*;

fn frame(number: u64) -> Duration {
    Duration::from_millis(1000 + 8 * number)
}

/// The host frames from `first` on that each wait in vain for the picture they ask for, until the
/// app is behind.
fn falls_behind(first: u64) -> Pacing {
    let mut pacing = Pacing::default();
    for number in first..first + u64::from(MISSES) {
        assert!(!pacing.shows_earlier(frame(number), false));
        if pacing.in_flight() {
            presents(&mut pacing, number);
        }
        pacing.request(frame(number), number);
        pacing.went_without(frame(number));
    }
    assert!(pacing.behind());
    pacing
}

fn presents(pacing: &mut Pacing, number: u64) {
    pacing.presented(frame(number), false, None, false);
}

#[test]
fn a_host_frame_shows_the_picture_before_until_the_app_rests() {
    let mut pacing = falls_behind(1);
    // Still in flight as the frame begins, or in between the two, it is the one shown.
    for number in 4..8 {
        assert!(pacing.shows_earlier(frame(number), false));
        presents(&mut pacing, number);
        pacing.request(frame(number), number);
        pacing.let_go(frame(number));
        assert!(pacing.shows_earlier(frame(number), false), "drawn again");
    }
    presents(&mut pacing, 8);
    assert!(pacing.shows_earlier(frame(8), false));
    // It was asked for nothing since, so what comes next shows in its own frame.
    assert!(!pacing.shows_earlier(frame(9), false));
    assert!(!pacing.behind());
}

/// A pen's stroke, and the frames of a stopped clock.
#[test]
fn a_frame_that_must_show_its_own_waits_for_it_however_late_the_app_was() {
    let mut pacing = falls_behind(1);
    assert!(!pacing.shows_earlier(frame(4), true));
    assert!(!pacing.behind());
}

/// One that crashed answers nothing, so it is not taken to be late.
#[test]
fn an_app_that_stops_while_it_is_late_is_late_no_more() {
    let mut pacing = falls_behind(1);
    pacing.stopped();
    assert!(!pacing.behind() && !pacing.in_flight());
    assert!(!pacing.frame_ended(frame(4)));
}

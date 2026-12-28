use super::*;

/// One asked for since the host's last frame, for the time of that, is the next frame's: an app
/// that brings none of them in time is behind as one asked in each frame is.
#[test]
fn a_frame_asked_for_ahead_counts_for_the_host_frame_it_is_for() {
    let mut pacing = Pacing::default();
    for number in 1..=u64::from(MISSES) {
        assert!(!pacing.behind());
        pacing.request(frame(number - 1), 2 * number - 1);
        pacing.asked_ahead();
        assert!(!pacing.shows_earlier(frame(number), false));
        pacing.went_without(frame(number));
        // Late for that frame alone, however many more pass until it comes.
        presents(&mut pacing, number);
    }
    assert!(pacing.behind());

    let mut pacing = Pacing::default();
    pacing.request(frame(0), 1);
    pacing.asked_ahead();
    for number in 1..=u64::from(MISSES) {
        pacing.shows_earlier(frame(number), false);
        pacing.went_without(frame(number));
    }
    assert!(!pacing.behind(), "one picture is late once");
}

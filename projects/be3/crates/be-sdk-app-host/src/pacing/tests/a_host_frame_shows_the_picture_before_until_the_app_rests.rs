use super::*;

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

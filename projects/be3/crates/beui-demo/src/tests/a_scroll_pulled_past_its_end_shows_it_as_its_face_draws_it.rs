use super::*;
use beui::TouchPhase;

#[test]
fn a_scroll_pulled_past_its_end_shows_it_as_its_face_draws_it() {
    let mut test = alone(WIDE, Page::Scrolling);
    let rested = test.rect_of("fading");
    let start = rested.min + Vec2::splat(20.0);
    let pulled = start + Vec2::new(0.0, 100.0);
    test.fingers(TouchPhase::Start, &[(1, start)]);
    test.fingers(TouchPhase::Move, &[(1, start + Vec2::new(0.0, 50.0))]);
    test.fingers(TouchPhase::Move, &[(1, pulled)]);
    assert_eq!(
        test.rect_of("fading"),
        rested,
        "pulled past its start, this one moves nothing"
    );
    test.snapshot("a_scroll_faded_past_its_start");

    test.fingers(TouchPhase::End, &[(1, pulled)]);
    test.settle();
    test.snapshot("a_faded_scroll_let_go");
}

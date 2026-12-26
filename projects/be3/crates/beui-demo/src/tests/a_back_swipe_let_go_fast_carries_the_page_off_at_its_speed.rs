use beui::{BackEdge, BackGesture};

use super::*;

const PHONE: Vec2 = Vec2::new(390.0, 844.0);
const RECORDED_FRAMES: usize = 5;

/// Swipes back on the Buttons page over a few frames and lets go while it still moves: the page
/// goes on at that speed, which beui-host's
/// `a_page_swiped_back_goes_on_at_the_speed_the_finger_has_as_it_lets_go` measures.
#[test]
fn a_back_swipe_let_go_fast_carries_the_page_off_at_its_speed() {
    let mut test = demo(PHONE);
    open(&mut test, Page::Buttons);
    test.frame(vec![Input::Back(BackGesture::Started {
        edge: BackEdge::Left,
    })]);
    for progress in [0.2, 0.5, 0.8] {
        test.frame(vec![Input::Back(BackGesture::Progressed(progress))]);
    }
    test.frame(vec![Input::Back(BackGesture::Invoked)]);
    for _ in 0..RECORDED_FRAMES {
        test.record();
        test.frame(Vec::new());
    }
    test.snapshot("a_back_swipe_let_go_fast_carries_the_page_off");
}

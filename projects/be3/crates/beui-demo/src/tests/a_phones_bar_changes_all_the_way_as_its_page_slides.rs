use beui::{BackEdge, BackGesture};

use super::*;

const PHONE: Vec2 = Vec2::new(390.0, 844.0);

/// Held by the gesture for as far as that moves the page, and then on its own.
#[test]
fn a_phones_bar_changes_all_the_way_as_its_page_slides() {
    let mut test = demo(PHONE);
    open(&mut test, Page::Docking);
    let sample = |test: &DocumentTest| text_center(test, "Switching tabs").x;
    let rest = sample(&test);
    test.frame(vec![Input::Back(BackGesture::Started {
        edge: BackEdge::Left,
    })]);
    for (progress, name) in [(1.0 / 3.0, "10"), (1.0, "30")] {
        test.frame(vec![Input::Back(BackGesture::Progressed(progress))]);
        test.snapshot(&format!("a_phones_bar_{name}_percent_through_a_slide"));
    }
    test.frame(vec![Input::Back(BackGesture::Invoked)]);
    for (from, name) in [(0.45, "50"), (0.85, "90")] {
        while (sample(&test) - rest) / PHONE.x < from {
            test.frame(Vec::new());
        }
        test.snapshot(&format!("a_phones_bar_{name}_percent_through_a_slide"));
    }
}

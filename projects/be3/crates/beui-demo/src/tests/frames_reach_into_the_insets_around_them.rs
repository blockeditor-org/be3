use super::*;

/// A picture between paragraphs, one at the top, one through two paddings, one its own card
/// stops, a scroll out to its card's edges, and a row whose words line up with those around it.
#[test]
fn frames_reach_into_the_insets_around_them() {
    let mut test = alone(WIDE, Page::Frames);
    reveal(&mut test, "demo.frames.insets");
    test.snapshot("frames_reach_into_the_insets_around_them");
}

use super::*;

#[test]
fn tabs_scroll_and_segments_ellipsize_without_room() {
    let mut test = alone(WIDE, Page::Choices);
    reveal(&mut test, "demo.choices.narrow");
    test.snapshot("tabs_scroll_and_segments_ellipsize_without_room");
}

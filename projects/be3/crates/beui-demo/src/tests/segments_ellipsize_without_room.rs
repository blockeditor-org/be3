use super::*;

#[test]
fn segments_ellipsize_without_room() {
    let mut test = alone(WIDE, Page::Choices);
    reveal(&mut test, "demo.choices.narrow");
    test.snapshot("segments_ellipsize_without_room");
}

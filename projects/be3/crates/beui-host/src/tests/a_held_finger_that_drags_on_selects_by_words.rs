use super::*;

#[test]
fn a_held_finger_that_drags_on_selects_by_words() {
    let _root = crate::reactive::RootScope::new();
    let mut text = TouchedText::new("one two three four");
    let (first, third) = (text.at(0, 8.0), text.at(0, 66.0));
    text.hold(first);
    assert_eq!(text.state.selection_ranges(), [0..3]);
    assert_eq!(
        text.offers(),
        [""; 0],
        "the menu waits for the finger to lift"
    );
    text.harness
        .touch(TouchPhase::Move, third - vec2(20.0, 0.0));
    text.harness.touch(TouchPhase::Move, third);
    text.harness.touch(TouchPhase::End, third);
    assert_eq!(text.state.selection_ranges(), [0..13]);
    assert_eq!(text.offers(), ["Copy", "Cut", "Paste", "Select All"]);
}

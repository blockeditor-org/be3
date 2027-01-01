use super::*;

#[test]
fn a_menu_a_tap_asked_for_comes_after_a_press_that_slips() {
    let _root = crate::reactive::RootScope::new();
    let mut text = TouchedText::new(&"Hello there\n".repeat(3));
    let (word, elsewhere) = (text.at(0, 8.0), text.at(1, 60.0));
    text.hold(word);
    text.harness.touch(TouchPhase::End, word);
    let copy = find_text(text.harness.document(), text.root, "Copy", Match::Exact);
    let copy = text.harness.center(copy.expect("the word can be copied"));
    text.tap(copy);
    text.tap(elsewhere);
    let apart = text.at(2, 8.0);
    let slipped = apart + vec2(40.0, 0.0);
    text.harness.touch(TouchPhase::Start, apart);
    text.harness.touch(TouchPhase::Move, slipped);
    text.harness.touch(TouchPhase::End, slipped);
    text.harness.advance(Duration::from_millis(400));
    assert_eq!(text.offers(), ["Paste", "Select All"]);
}

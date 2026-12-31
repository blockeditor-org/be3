use super::*;

#[test]
fn a_tap_soon_after_copying_offers_to_paste() {
    let _root = crate::reactive::RootScope::new();
    let mut text = TouchedText::new("Hello there");
    let (word, elsewhere) = (text.at(0, 8.0), text.at(0, 60.0));
    text.hold(word);
    text.harness.touch(TouchPhase::End, word);
    let copy = find_text(text.harness.document(), text.root, "Copy", Match::Exact);
    let copy = text.harness.center(copy.expect("the word can be copied"));
    text.tap(copy);

    text.tap(elsewhere);
    assert_eq!(text.offers(), [""; 0], "a second tap may follow");
    text.harness.advance(Duration::from_millis(400));
    assert_eq!(text.offers(), ["Paste", "Select All"]);

    text.harness.advance(Duration::from_secs(15));
    text.tap(word);
    text.harness.advance(Duration::from_millis(400));
    assert_eq!(text.offers(), [""; 0]);
}

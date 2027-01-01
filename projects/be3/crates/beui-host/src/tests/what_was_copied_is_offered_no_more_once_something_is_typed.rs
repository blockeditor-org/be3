use super::*;

#[test]
fn what_was_copied_is_offered_no_more_once_something_is_typed() {
    let _root = crate::reactive::RootScope::new();
    for typed in [
        None,
        Some(Key::Enter),
        Some(Key::Backspace),
        Some(Key::Delete),
    ] {
        let mut text = TouchedText::new("Hello there");
        let (word, elsewhere) = (text.at(0, 8.0), text.at(0, 60.0));
        text.hold(word);
        text.harness.touch(TouchPhase::End, word);
        let copy = find_text(text.harness.document(), text.root, "Copy", Match::Exact);
        let copy = text.harness.center(copy.expect("the word can be copied"));
        text.tap(copy);
        text.tap(elsewhere);
        match typed {
            None => text.harness.type_text("a"),
            Some(key) => {
                text.harness.key(key, Modifiers::NONE);
            }
        }
        text.harness.advance(Duration::from_millis(400));
        assert_eq!(text.offers(), [""; 0], "nor by the tap before it");
        text.tap(word);
        text.harness.advance(Duration::from_millis(400));
        assert_eq!(text.offers(), [""; 0]);
    }
}

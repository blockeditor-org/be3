use super::*;

#[test]
fn someone_elses_words_above_a_texts_menu_move_it_with_its_text() {
    let _root = crate::reactive::RootScope::new();
    let mut text = TouchedText::new(&"Hello there\n".repeat(8));
    let caret = text.at(5, 0.0);
    text.tap(caret);
    text.tap(caret);
    let before = text.paste().expect("the menu is open");
    // Beside the caret, then a line above it.
    for (words, down) in [("Oh. ", 0.0), ("One more\n", 24.0)] {
        text.edited_behind(0, words);
        text.harness.frame(Vec::new());
        assert!(text.paste().is_some(), "{words:?} hides it for no moment");
        text.harness.settle();
        let after = text.paste().expect("it stays open");
        assert!((after.top() - before.top() - down).abs() < 3.0, "{after:?}");
    }
}

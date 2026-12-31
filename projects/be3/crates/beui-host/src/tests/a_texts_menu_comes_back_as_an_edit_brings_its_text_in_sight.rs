use super::*;

#[test]
fn a_texts_menu_comes_back_as_an_edit_brings_its_text_in_sight() {
    let _root = crate::reactive::RootScope::new();
    let mut text = TouchedText::new(&"Hello there\n".repeat(8));
    let caret = text.at(5, 0.0);
    text.tap(caret);
    text.tap(caret);
    let more = "One more\n".repeat(40);
    text.edited_behind(0, &more);
    text.harness.settle();
    let hidden = text.paste().is_none();
    text.edited_behind(more.len(), "");
    text.harness.settle();
    assert!(hidden && text.paste().is_some());
}

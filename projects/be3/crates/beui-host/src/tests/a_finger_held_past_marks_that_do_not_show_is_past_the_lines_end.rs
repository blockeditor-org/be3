use super::*;

#[test]
fn a_finger_held_past_marks_that_do_not_show_is_past_the_lines_end() {
    let _root = crate::reactive::RootScope::new();
    let mut text = TouchedText::new("first\nsome **bold**\nlast");
    let markdown = beui_text_editor_core::TextLanguage::Markdown;
    crate::native::with_reactive_scope(text.harness.document_mut(), || {
        let language = beui_text_editor_core::EditorCommand::SetLanguage(markdown);
        text.state.execute(language);
    });
    text.harness.settle();
    let past = text.at(1, 200.0);
    text.hold(past);
    let ranges = text.state.selection_ranges();
    assert!(ranges[0].is_empty(), "no word is selected: {ranges:?}");
    assert_eq!(text.offers(), ["Paste", "Select All"]);
}

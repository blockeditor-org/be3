use super::*;
use be_sdk_text::live_text::Outgoing;
use be_type_text::{TextBlock, TextLanguage};

#[test]
fn a_text_in_a_language_the_editor_does_not_know_is_plain_and_keeps_its_name() {
    let python = TextLanguage::of("py");
    let mut content = TextBlock::new("x = 1")
        .with_language(python.clone())
        .content();
    let document = BlockDocument::new(TextBody);
    document.adopt(&content);
    assert_eq!(
        document.read().map(|read| read.language()),
        Some(beui_text_editor_core::TextLanguage::PlainText)
    );

    document.edit(Vec::new(), &mut |edit| edit.replace(4, 1, b"2"));
    for outgoing in document.take_outgoing() {
        if let Outgoing::Edit(edit) = outgoing {
            content.apply(&edit);
        }
    }
    assert_eq!(TextBlock::text(&content), "x = 2");
    assert_eq!(content.root().language, python);
}

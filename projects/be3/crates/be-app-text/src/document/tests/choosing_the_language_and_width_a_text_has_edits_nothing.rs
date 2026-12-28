use be_type_text::{TextBlock, TextLanguage};
use beui_text_editor_core::TextIndentation;

use super::*;

/// So a text whose language the editor doesn't know keeps its name, and one another device wrote
/// otherwise keeps its bytes, which would clash with a change made elsewhere.
#[test]
fn choosing_the_language_and_width_a_text_has_edits_nothing() {
    let content = TextBlock::new("x")
        .with_language(TextLanguage::of("py"))
        .content();
    let document = BlockDocument::new(TextBody);
    document.adopt(&content);
    document.set_language(beui_text_editor_core::TextLanguage::PlainText);
    document.set_indentation(TextIndentation::Spaces { width: 2 });
    assert!(document.take_outgoing().is_empty());
    document.set_language(beui_text_editor_core::TextLanguage::Rust);
    assert_eq!(document.take_outgoing().len(), 1);
}

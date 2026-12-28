use super::*;
use crate::document::{block_language, editor_language};
use beui_text_editor_core::TextLanguage;

/// A text holds the name, which every later build must take for the same language.
#[test]
fn each_language_is_saved_by_the_name_it_was() {
    for (language, name) in [
        (TextLanguage::Markdown, "md"),
        (TextLanguage::PlainText, "txt"),
        (TextLanguage::Rust, "rs"),
        (TextLanguage::Zig, "zig"),
        (TextLanguage::Toml, "toml"),
    ] {
        assert_eq!(block_language(language).extension(), name);
        let read = editor_language(&be_type_text::TextLanguage::of(name));
        assert_eq!(read, language, "{name}");
    }
}

use be_block_model::{Document, Model, Text};
use be_wasm_schema::Schema;

use super::*;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct NewerText {
    language: NewerLanguage,
    indentation: be_type_text::TextIndentation,
    body: Text,
}

/// As `TextLanguage`, with one more.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum NewerLanguage {
    #[default]
    #[schema(default)]
    Markdown,
    PlainText,
    Rust,
    Zig,
    Toml,
    Swift,
}

/// Its text is shown, plainly, but not written: setting its language here would lose what the
/// newer version calls it, and what is typed might not be right for it.
#[test]
fn a_text_of_a_language_only_a_newer_version_knows_is_plain_and_read_only() {
    let newer = Document::new(&NewerText {
        language: NewerLanguage::Swift,
        body: Text::from("**let** one = 1"),
        ..NewerText::default()
    });
    let mut editor = BeuiTest::editing(Uuid::new_v4());
    editor.hold(
        None,
        TextContent::from_bytes(&newer.to_bytes()).expect("the text reads"),
    );
    editor.run();
    editor.snapshot("a_text_of_a_language_only_a_newer_version_knows_is_plain");
    editor.click("text.surface");
    editor.type_text("two");
    assert_eq!(text(&editor), "**let** one = 1");
}

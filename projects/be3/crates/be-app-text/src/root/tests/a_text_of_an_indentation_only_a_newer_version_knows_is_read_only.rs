use be_block_model::{Document, Model, Text};
use be_wasm_schema::Schema;

use super::*;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct NewerText {
    language: be_type_text::TextLanguage,
    indentation: Option<NewerIndentation>,
    body: Text,
}

/// As `TextIndentation`, with one more.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum NewerIndentation {
    Tabs,
    Spaces {
        #[schema(default = 2)]
        width: u8,
    },
    Elastic,
}

impl Default for NewerIndentation {
    fn default() -> Self {
        Self::Spaces { width: 2 }
    }
}

/// Its text is shown but not written: what its object takes here may not be right for it.
#[test]
fn a_text_of_an_indentation_only_a_newer_version_knows_is_read_only() {
    let newer = Document::new(&NewerText {
        indentation: Some(NewerIndentation::Elastic),
        body: Text::from("**let** one = 1"),
        ..NewerText::default()
    });
    let mut editor = BeuiTest::editing(Uuid::new_v4());
    editor.hold(
        None,
        TextContent::from_bytes(&newer.to_bytes()).expect("the text reads"),
    );
    editor.run();
    editor.click("text.surface");
    editor.type_text("two");
    assert_eq!(text(&editor), "**let** one = 1");
}

use be_block_model::{Change, Edit, ObjectId};

use super::*;
use crate::TextIndentation;

/// `text`, whose language another device wrote as `name`, past `TextLanguage::of`.
fn named(name: &str) -> TextContent {
    edited(
        &TextBlock::of(""),
        [Edit::from(Change::Set {
            object: ObjectId::ROOT,
            field: TextBlock::LANGUAGE.index(),
            list: None,
            value: be_wasm_schema::encode(&name.to_owned())
                .expect("it encodes")
                .into(),
        })],
    )
}

#[test]
fn a_language_and_a_width_out_of_bounds_read_as_ones_within_and_keep_their_bytes() {
    let long = "x".repeat(1 << 20);
    for name in ["RS", "r\ns", "../x", &long] {
        let text = named(name);
        assert_eq!(text.root().language, TextLanguage::of("txt"));
        let saved = TextContent::decode(&text.encode()).expect("it reads");
        assert_eq!(saved.encode(), named(name).encode());
        assert_ne!(saved.encode(), named("txt").encode());
    }
    assert_eq!(named("rs").root().language, TextLanguage::of("RS"));
    assert_eq!(named("md").root().language, TextLanguage::default());

    for (stored, read) in [(0, 1), (4, 4), (255, 8)] {
        let set = TextBlock::INDENTATION.set(
            ObjectId::ROOT,
            &Some(TextIndentation::Spaces { width: stored }),
        );
        let text = edited(&TextBlock::of(""), [Edit::from(set)]);
        assert_eq!(
            TextBlock::indentation(&text),
            TextIndentation::Spaces { width: read }
        );
    }
}

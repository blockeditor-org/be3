use super::*;

/// For good: a frozen text that never named a language holds none.
#[test]
fn a_text_stored_without_a_language_is_markdown() {
    let stored = TextContent::default().encode();
    let markdown = TextBlock::of("").encode();
    assert_eq!(markdown, stored, "Markdown is not written out");
    let read = TextContent::decode(&stored).expect("it reads");
    assert_eq!(read.root().language.extension(), "md");
}

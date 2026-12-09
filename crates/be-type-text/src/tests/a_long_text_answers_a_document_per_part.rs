use std::collections::HashSet;

use be_block_content::{BlockContent, PartReader};

use super::*;

/// A text long enough to be saved in parts answers a document per part, keyed by the part's
/// hash, which together hold the whole text; a short one stays one document.
#[test]
fn a_long_text_answers_a_document_per_part() {
    let source = "a line of the long text that repeats\n".repeat(10_000);
    let content = TextBlock::new(source.as_str()).content();
    let parts = PartReader::new(|_, _, _| panic!("text is loaded whole and reads no part"));
    let documents = pollster::block_on(content.search_text(None, &HashSet::new(), parts))
        .expect("text answers its documents");
    assert!(documents.len() > 3, "{} documents", documents.len());
    assert!(
        documents
            .iter()
            .all(|document| document.key.starts_with("part.") && document.name.is_none()),
        "each document is a part's"
    );
    let whole: String = documents
        .iter()
        .map(|document| document.body.as_deref().expect("nothing is indexed yet"))
        .collect();
    assert_eq!(whole, source);
}

use std::collections::HashSet;

use be_block_content::{BlockContent, PartReader};

use super::*;

/// A text long enough to be saved in parts answers a document per part, keyed by the part's
/// hash, which together hold the whole text, and a seam of the text either side of where each
/// two meet.
#[test]
fn a_long_text_answers_a_document_per_part() {
    let source = "a line of the long text that repeats\n".repeat(10_000);
    let content = TextBlock::new(source.as_str()).content();
    let parts = PartReader::new(|_, _, _| panic!("text is loaded whole and reads no part"));
    let documents = pollster::block_on(content.search_text(None, &HashSet::new(), parts))
        .expect("text answers its documents");
    assert!(documents.len() > 3, "{} documents", documents.len());
    let (parts, seams): (Vec<_>, Vec<_>) = documents
        .iter()
        .partition(|document| document.key.starts_with("part."));
    assert!(
        seams.iter().all(|seam| seam.key.starts_with("seam.")),
        "the rest are seams"
    );
    assert_eq!(
        seams.len(),
        parts.len() - 1,
        "a seam between each two parts"
    );
    let whole: String = parts
        .iter()
        .map(|document| document.body.as_deref().expect("nothing is indexed yet"))
        .collect();
    assert_eq!(whole, source);
    for seam in seams {
        let body = seam.body.as_deref().expect("nothing is indexed yet");
        assert!(body.len() <= 512 && source.contains(body), "{body:?}");
    }
}

use super::*;

#[test]
fn sealing_after_a_keystroke_into_a_long_text_chunks_and_hashes_about_one_part() {
    let chunked = || crate::parts::CHUNKED.with(std::cell::Cell::get);
    let cut_afresh = |document: &Document<Note>| {
        crate::parts::split_document(document.to_stored(), &mut crate::parts::Chunks::default())
    };
    let mut document = note(&prose(11, 200_000));
    let first = document.to_parts();
    assert!(first.children().len() > 10, "the text splits into parts");

    let before = chunked();
    typed_into(&mut document, 600_000, "k");
    let typed = document.to_parts();
    assert!(chunked() - before <= 2, "a key cuts {} chunks", chunked() - before);
    assert_eq!(typed, cut_afresh(&document), "as a cut from scratch");

    // Search reads the same cut, and cuts nothing again.
    let before = chunked();
    let text_parts = document.text_parts(ObjectId::ROOT, Note::BODY);
    assert_eq!(chunked(), before);
    let hashes: Vec<_> = text_parts.iter().map(|(_, hash, _)| *hash).collect();
    let parts: Vec<_> = typed.children().iter().map(crate::DocumentPart::hash).collect();
    assert_eq!(hashes, parts);

    // Removing what was typed comes back to the first cut.
    let before = chunked();
    let removed = body_edit(&document, |body| body.delete(600_000..600_001));
    document.apply(&removed);
    assert!(chunked() - before <= 2);
    assert_eq!(document.to_parts(), first);
}

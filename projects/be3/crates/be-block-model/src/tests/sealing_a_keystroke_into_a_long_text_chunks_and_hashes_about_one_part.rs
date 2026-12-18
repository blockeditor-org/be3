use super::*;

/// The parts' hashes of `document`, in order.
fn hashes(document: &Document<Note>) -> Vec<be_block_store::Hash> {
    document
        .to_parts()
        .all()
        .into_iter()
        .map(crate::DocumentPart::hash)
        .collect()
}

/// Sealing a keystroke into a text of a megabyte chunks and hashes about one part of it: the
/// chunks around the keystroke, not the whole text (`parts::Chunked`). It splits the text into
/// the very parts splitting it afresh does, and a keystroke at its start or end costs no more.
#[test]
fn sealing_a_keystroke_into_a_long_text_chunks_and_hashes_about_one_part() {
    // About a megabyte: its words average six bytes with the space after each.
    let text = prose(1, 180_000);
    assert!(text.len() > 1_000_000, "{} bytes", text.len());
    let document = note(&text);
    let sealed = hashes(&document);
    let whole = crate::parts::counted::hashed();
    assert!(
        whole >= 32,
        "the first seal chunks the whole text: {whole} chunks"
    );
    assert_eq!(hashes(&document), sealed, "sealing again changes nothing");

    // Typed one after another, each into the text as the one before left it.
    let (mut typed, mut document) = (text, document);
    for at in [typed.len() / 2, 0, typed.len() + 1] {
        typed.insert(at, 'x');
        let wanted = note(&typed);
        let mut edited = document.clone();
        edited.apply(&Edit(document.changes_to(&wanted)));
        let before = crate::parts::counted::hashed();
        let parts = hashes(&edited);
        let hashed = crate::parts::counted::hashed() - before;
        assert!(
            hashed <= 2,
            "a keystroke at {at} chunks and hashes {hashed} parts of the text, not about one"
        );
        // The text's parts are those of a document never split before, which chunks it all
        // afresh; the root, which holds how the text was typed, is the edited document's own.
        assert_eq!(
            parts[1..],
            hashes(&note(&typed))[1..],
            "a keystroke at {at} splits the text as afresh"
        );
        let before = crate::parts::counted::hashed();
        let found = edited.text_parts(ObjectId::ROOT, Note::BODY);
        assert!(
            crate::parts::counted::hashed() - before <= 2,
            "searching it after the seal chunks it no more"
        );
        assert!(
            found.iter().all(|(_, hash, _)| parts.contains(hash)),
            "the search's parts are the seal's"
        );
        document = edited;
    }
}

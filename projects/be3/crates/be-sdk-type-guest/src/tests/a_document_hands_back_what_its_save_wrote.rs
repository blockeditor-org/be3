use super::*;

/// A document edited since it loaded learns what a save wrote its parts as
/// (`BlockContent::saved`), so the next save hands those back as they were rather than send
/// them again: unchanged, the whole document is the part the save wrote.
#[test]
fn a_document_hands_back_what_its_save_wrote() {
    let body: String = (0..200_000u32)
        .map(|index| char::from(b'a' + (index.wrapping_mul(2_654_435_761) >> 27) as u8 % 26))
        .collect();
    let mut content = prose_of(&body);
    let vault = vault();
    let written = content.parts();
    let manifest = vault
        .write(SEALING, ProseContent::CONTENT_TYPE, written.clone())
        .unwrap();
    let outline = vault
        .outline(&manifest)
        .unwrap()
        .expect("the save wrote parts");
    let saved = written
        .saved_as(&outline)
        .expect("the commit has the parts' shape");
    assert!(
        saved.len() > 5,
        "the body was saved in parts: {}",
        saved.len()
    );
    content.saved(&saved);
    assert_eq!(
        content.parts(),
        be_block_store::Part::Reused(outline.reference)
    );
}

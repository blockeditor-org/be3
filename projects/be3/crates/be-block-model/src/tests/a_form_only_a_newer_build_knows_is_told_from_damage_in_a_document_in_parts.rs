use super::*;

/// A block saved in parts that holds a value of a wire type a later build added is a newer
/// build's, not a damaged one, so a device that holds it leaves it as it is.
#[test]
fn a_form_only_a_newer_build_knows_is_told_from_damage_in_a_document_in_parts() {
    let document = note(&prose(1, 30_000));
    let root = document.to_parts();
    assert!(!root.children().is_empty(), "it is saved in parts");
    let mut bytes = Vec::new();
    root.write(&mut bytes);
    assert_eq!(Document::<Note>::from_bytes(&bytes).as_ref(), Ok(&document));

    // Field 15 beside the note's own, of wire type 12. The root part's length, after its key, is
    // two bytes behind the one that says so.
    let length = u16::from_le_bytes([bytes[2], bytes[3]]);
    assert_eq!(
        (bytes[1], 4 + usize::from(length)),
        (0xfd, root.bytes().len())
    );
    bytes[2..4].copy_from_slice(&(length + 1).to_le_bytes());
    bytes.insert(4 + usize::from(length), 0xfc);
    assert_eq!(
        Document::<Note>::from_bytes(&bytes).err(),
        Some(Misread::Newer)
    );
}

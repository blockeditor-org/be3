use super::*;

#[test]
fn a_blob_made_of_a_stored_part_reuses_it_without_its_bytes() {
    // A file its host streamed into the store: the blob holds the part, not its bytes, and
    // saves it as it is, after its own header.
    let payload = PartRef::Chunk(be_lib_parts::ChunkRef {
        hash: be_lib_parts::Hash::of(b"a dropped file"),
        length: 70_000,
    });
    let content = BytesContent::stored(header("dropped.png"), payload);
    assert!(!content.is_loaded(), "its payload stays in the store");
    assert!(content.data().is_empty());
    assert_eq!(content.payload_length(), 70_000);

    let Part::Node {
        parts: children, ..
    } = content.parts()
    else {
        panic!("a blob is saved as a node of parts");
    };
    let [header_part, reused] = &children[..] else {
        panic!("its header and its payload: {children:?}");
    };
    assert_eq!(header_part.length(), content.payload_range().start);
    assert!(
        matches!(reused, Part::Reused(part) if *part == payload),
        "the payload is the stored part, reused: {reused:?}"
    );
}

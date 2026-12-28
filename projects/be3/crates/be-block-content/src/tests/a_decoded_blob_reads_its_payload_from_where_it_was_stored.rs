use super::*;

/// A header as a newer build writes it.
#[derive(Schema)]
#[schema(unfrozen)]
struct LaterHeader {
    source_name: String,
    media_type: String,
    added: u64,
}

/// A blob decoded from its stored form reports where its payload is there, even when its header
/// would encode to another length now (here one stored with a field this build does not know),
/// and goes back to encoding the header once the header changes.
#[test]
fn a_decoded_blob_reads_its_payload_from_where_it_was_stored() {
    let payload = b"pixels".to_vec();
    let start = image("frame.png", &payload).payload_range().start;
    let Header {
        source_name,
        media_type,
    } = header("frame.png");
    let later = LaterHeader {
        source_name,
        media_type,
        added: 7,
    };
    let mut stored = be_wasm_schema::encode_head(&later, 6).unwrap();
    let moved = stored.len() as u64;
    assert!(moved > start);
    stored.extend_from_slice(&payload);

    let mut decoded = BytesContent::decode(&stored).unwrap();
    assert_eq!(decoded.payload_range(), moved..moved + 6);
    assert_eq!(decoded.data(), payload.as_slice());

    decoded.set_header(header("other.png"));
    assert_eq!(
        decoded.payload_range(),
        image("other.png", &payload).payload_range()
    );
}

use super::*;

/// A blob decoded from only the start of its stored form (its header, the payload left in the
/// store) answers where its payload is. A header edited since, which encodes longer (an image
/// recording its size), moves where the payload starts as its replica's content has it, and keeps
/// its length.
#[test]
fn a_blob_decoded_without_its_payload_keeps_its_payloads_range_as_its_header_grows() {
    let payload = b"pixels of a picture".to_vec();
    let whole = image("frame.png", &payload);
    let range = whole.payload_range();
    assert_eq!(range.end, whole.encode().len() as u64);

    let mut decoded = BytesContent::decode(&whole.encode()[..range.start as usize]).unwrap();
    assert_eq!(decoded.payload_range(), range);

    let longer = "a much longer name for the frame.png";
    decoded.set_header(header(longer));
    assert!(decoded.payload_range().start > range.start);
    assert_eq!(
        decoded.payload_range(),
        image(longer, &payload).payload_range()
    );
}

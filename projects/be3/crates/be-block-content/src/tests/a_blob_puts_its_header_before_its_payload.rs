use super::*;

#[test]
fn a_blob_puts_its_header_before_its_payload() {
    let payload: Vec<u8> = (0..=255u8).cycle().take(10_000).collect();
    let content = image("frame.png", &payload);
    let encoded = content.encode();

    let start = content.payload_range().start as usize;
    assert!(start < 64, "the header took {start} bytes");
    assert_eq!(&encoded[start..], payload.as_slice());

    let header_only = BytesContent::decode(&encoded[..start]).unwrap();
    assert_eq!(header_only.header(), &header("frame.png"));
    assert!(header_only.data().is_empty() && !header_only.is_loaded());
    assert_eq!(header_only.payload_range(), content.payload_range());

    assert_eq!(BytesContent::decode(&encoded).unwrap(), content);
    assert_eq!(
        BytesContent::decode(&encoded[..start - 1]),
        Err(ContentError::Malformed("header"))
    );
    for broken in [
        &encoded[..encoded.len() - 1],
        &[&encoded[..], b"!"].concat(),
    ] {
        assert_eq!(
            BytesContent::decode(broken),
            Err(ContentError::Malformed("payload length"))
        );
    }
}

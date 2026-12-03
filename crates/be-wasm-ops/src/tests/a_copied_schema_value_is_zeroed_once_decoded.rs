use super::*;

/// A value's be-wasm-schema bytes that a deserializer copies out of the frame (`wire::Schema`
/// borrows them where they lie otherwise) are zeroed once decoded, whether they decoded or not:
/// a secret argument leaves no copy behind.
#[test]
fn a_copied_schema_value_is_zeroed_once_decoded() {
    let secret: Vec<u8> = b"hunter2".to_vec();
    let (decoded, copy) = wire::decode_copy::<Vec<u8>>(be_wasm_schema::encode(&secret).unwrap());
    assert_eq!(decoded.unwrap(), secret);
    assert!(
        !copy.is_empty() && copy.iter().all(|byte| *byte == 0),
        "{copy:?}"
    );

    let (decoded, copy) = wire::decode_copy::<Result<Vec<u32>, String>>(vec![0xff]);
    assert!(decoded.is_err());
    assert!(copy.iter().all(|byte| *byte == 0), "{copy:?}");

    // From the frame itself, as postcard reads it, nothing is copied: the frame is what its
    // host zeroes (`scrub`).
    let framed = postcard::to_stdvec(&wire::Encoded::<wire::Schema, _>::new(&secret)).unwrap();
    let read = postcard::from_bytes::<wire::Decoded<wire::Schema, Vec<u8>>>(&framed)
        .unwrap()
        .0;
    assert_eq!(read, secret);
}

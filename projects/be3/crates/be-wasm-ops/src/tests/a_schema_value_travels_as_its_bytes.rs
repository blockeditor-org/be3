use super::*;

/// A value carried in be-wasm-schema's format (`wire::Schema`) is its bytes in the frame, and
/// reads back; bytes that are no such value are refused.
#[test]
fn a_schema_value_travels_as_its_bytes() {
    let value: Result<Vec<u32>, String> = Ok(vec![1, 2, 3]);
    let framed = postcard::to_stdvec(&wire::Encoded::<wire::Schema, _>::new(&value)).unwrap();
    let schema = be_wasm_schema::encode(&value).unwrap();
    assert!(
        framed.ends_with(&schema),
        "the frame holds its bytes as they are"
    );
    let read =
        postcard::from_bytes::<wire::Decoded<wire::Schema, Result<Vec<u32>, String>>>(&framed)
            .unwrap()
            .0;
    assert_eq!(read, value);
    let junk = postcard::to_stdvec(&serde_bytes::Bytes::new(&[0xff])).unwrap();
    assert!(
        postcard::from_bytes::<wire::Decoded<wire::Schema, Result<Vec<u32>, String>>>(&junk)
            .is_err()
    );
}

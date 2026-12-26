use crate::peer::forks::SharedHead;

/// The account's block keeps each shared head as be-wasm-schema's bytes: they read back as
/// written, name their fields, and anything else is refused rather than misread.
#[test]
fn a_shared_head_is_kept_in_the_one_format() {
    let head = SharedHead {
        size: 3,
        root: [7; 32],
        signature: vec![1, 2, 3],
        updated: -1,
    };
    let bytes = head.encode();
    assert_eq!(SharedHead::decode(&bytes), Some(head.clone()));
    assert_eq!(
        be_wasm_schema::decode_canonical::<SharedHead>(&bytes),
        Ok(head)
    );
    let dumped = be_wasm_schema::dump_as::<SharedHead>(&bytes).unwrap();
    assert_eq!(
        dumped,
        format!(
            "size 1: 3\nroot 2: 32 bytes {}\nsignature 3: 3 bytes 010203\nupdated 4: -1\n",
            "07".repeat(32)
        )
    );
    assert_eq!(SharedHead::decode(&bytes[..bytes.len() - 1]), None);
}

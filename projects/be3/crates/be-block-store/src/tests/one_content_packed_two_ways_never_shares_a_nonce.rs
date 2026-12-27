use super::*;
use crate::packing;
use std::collections::HashSet;

/// The nonce of content is derived from the bytes encrypted and from how they are packed, so
/// neither one content packed two ways nor equal bytes marked two ways share it.
#[test]
fn one_content_packed_two_ways_never_shares_a_nonce() {
    let key = ContentKey::from_bytes([1; 32]);
    let plain = b"the same content, packed two ways, ".repeat(100);
    let (mark, packed) = packing::pack(&plain).unwrap();
    assert_eq!(mark, packing::ZSTD);
    let nonce = |mark, bytes: &[u8]| {
        let sealed = key.seal(id(1), Uuid::nil(), mark, bytes, true);
        assert_eq!(sealed, key.seal(id(1), Uuid::nil(), mark, bytes, true));
        sealed[21..45].to_vec()
    };
    let nonces = HashSet::from([
        nonce(packing::PLAIN, &plain),
        nonce(packing::ZSTD, &packed),
        nonce(packing::PLAIN, &packed),
        nonce(2, &packed),
    ]);
    assert_eq!(nonces.len(), 4);
}

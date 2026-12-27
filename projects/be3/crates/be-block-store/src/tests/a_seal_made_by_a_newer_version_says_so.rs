use super::*;
use crate::packing;

/// A tag or a packing this build does not know is a newer version's, not damage; a packing
/// changed after it was sealed opens nothing.
#[test]
fn a_seal_made_by_a_newer_version_says_so() {
    let keyring = keys(1);
    let sealed = keyring.seal(id(1), b"what a newer version saved").unwrap();
    let mut tagged = sealed.clone();
    tagged[3] = b'L';
    assert!(matches!(keyring.open(&tagged), Err(StoreError::Newer)));
    assert!(matches!(sealed_key(&tagged), Err(StoreError::Newer)));

    for packing in [packing::ZSTD, 2, u8::MAX] {
        let mut flipped = sealed.clone();
        flipped[20] = packing;
        assert!(matches!(keyring.open(&flipped), Err(StoreError::Corrupt)));
    }

    for length in [6, packing::LONGEST + 1] {
        let refused = packing::unpack(2, b"packed".to_vec(), length);
        assert!(matches!(refused, Err(StoreError::Newer)));
    }
}

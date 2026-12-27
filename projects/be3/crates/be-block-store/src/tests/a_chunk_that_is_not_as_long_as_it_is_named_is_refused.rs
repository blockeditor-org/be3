use super::*;
use crate::packing::{LONGEST, PLAIN, ZSTD, pack, unpack};
use be_lib_parts::{ChunkRef, PartRef};

/// What names a chunk says how long it is unpacked. A chunk of any other length, or one named as
/// longer than chunks are, is refused, before the length it is named by is allocated.
#[test]
fn a_chunk_that_is_not_as_long_as_it_is_named_is_refused() {
    let vault = Vault::new(MemoryStore::new(), keys(1));
    for content in [vec![0; 10_000], pseudorandom(10_000, 3)] {
        let manifest = vault.write(id(1), CONTENT, &content[..]).unwrap();
        let hash = manifest.root.unwrap().hash();
        for length in [1, 9_999, 10_001, 4 << 20, (4 << 20) + 1, u32::MAX] {
            let named = Manifest {
                root: Some(PartRef::Chunk(ChunkRef { hash, length })),
                ..manifest.clone()
            };
            assert!(matches!(vault.read(&named), Err(StoreError::Corrupt)));
        }
    }

    // As long as it says, but too long for a chunk.
    let zeros = vec![0; LONGEST + 1];
    let (mark, packed) = pack(&zeros).unwrap();
    assert_eq!(mark, ZSTD);
    let refused = unpack(mark, packed.into_owned(), zeros.len());
    assert!(matches!(refused, Err(StoreError::Corrupt)));
    let refused = unpack(PLAIN, zeros, LONGEST + 1);
    assert!(matches!(refused, Err(StoreError::Corrupt)));

    // A frame that names fewer bytes than it unpacks to: its length is the two bytes after its
    // magic and its descriptor, less 256.
    let (_, packed) = pack(&[0; 1_000]).unwrap();
    let mut packed = packed.into_owned();
    assert_eq!(packed[5..7], (1_000u16 - 256).to_le_bytes());
    packed[5..7].copy_from_slice(&(600u16 - 256).to_le_bytes());
    let refused = unpack(ZSTD, packed, 600);
    assert!(matches!(refused, Err(StoreError::Corrupt)));
}

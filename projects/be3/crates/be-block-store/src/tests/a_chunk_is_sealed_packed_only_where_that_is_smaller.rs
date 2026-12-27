use super::*;
use be_lib_parts::{Part, PartRef};

/// Bytes that do not shrink, as a JPEG's do not, are sealed as they are; text is packed, and
/// both read back, whole and in part, and after a rotation.
#[test]
fn a_chunk_is_sealed_packed_only_where_that_is_smaller() {
    let keys = keys(1);
    keys.insert(id(2), ContentKey::from_bytes([2; 32]), Uuid::nil());
    let vault = Vault::new(MemoryStore::new(), keys);
    let picture = pseudorandom(100_000, 7);
    let text = b"A chunk is packed before it is sealed. ".repeat(2_000);
    for (content, packed) in [(picture, false), (text, true)] {
        let manifest = vault.write(id(1), CONTENT, &content[..]).unwrap();
        let Some(PartRef::Chunk(chunk)) = manifest.root else {
            panic!("one chunk holds it");
        };
        assert_eq!(chunk.length as usize, content.len());
        let sealed = vault.store().get(chunk.hash).unwrap().unwrap();
        assert_eq!(sealed[20], u8::from(packed));
        match packed {
            true => assert!(sealed.len() < content.len() / 10),
            false => assert_eq!(sealed.len(), 21 + 24 + content.len() + 16),
        }
        assert_eq!(vault.read(&manifest).unwrap(), content);
        assert_eq!(
            vault.read_range(&manifest, 40_000, 900).unwrap(),
            content[40_000..40_900]
        );
        let reused = Part::Reused(PartRef::Chunk(chunk));
        let resealed = vault.write(id(2), CONTENT, reused).unwrap();
        assert_ne!(resealed, manifest);
        assert_eq!(vault.read(&resealed).unwrap(), content);
        assert_eq!(vault.write(id(2), CONTENT, &content[..]).unwrap(), resealed);
    }
}

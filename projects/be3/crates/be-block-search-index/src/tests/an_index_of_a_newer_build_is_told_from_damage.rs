use be_block_content::{Misread, Stored};
use be_wasm_schema::Schema;

use super::*;

#[derive(Schema)]
#[schema(unfrozen)]
struct LaterHeader {
    index: LaterIndex,
}

/// An `Index` as a later build may write it: its fields, and one that must be understood.
#[derive(Default, Schema)]
#[schema(unfrozen)]
struct LaterIndex {
    watermark: u64,
    segments: Vec<u8>,
    retired: Vec<u8>,
    removed_blocks: Vec<u8>,
    table: Vec<u8>,
    #[schema(critical)]
    ranks: u32,
}

#[test]
fn an_index_of_a_newer_build_is_told_from_damage() {
    let index = LaterIndex {
        ranks: 1,
        ..LaterIndex::default()
    };
    let later = be_wasm_schema::encode_head(&LaterHeader { index }, 0).unwrap();
    let misread = |bytes: &[u8]| {
        SearchIndexContent::from_stored(&Stored::unsaved(bytes.to_vec()))
            .err()
            .map(|error| error.misread())
    };
    assert_eq!(misread(&SearchIndexContent::default().encode()), None);
    assert_eq!(misread(&later), Some(Misread::Newer));
    for cut in 0..later.len() {
        assert_eq!(misread(&later[..cut]), Some(Misread::Damaged), "{cut}");
    }
}

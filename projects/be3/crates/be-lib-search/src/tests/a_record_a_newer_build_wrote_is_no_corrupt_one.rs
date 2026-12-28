use super::*;

/// A part's name as a later build may write it: its fields, and one that must be understood.
#[derive(be_wasm_schema::Schema)]
#[schema(unfrozen)]
struct LaterName {
    origin: Id,
    kind: PartKind,
    #[schema(critical)]
    shard: u32,
}

/// Whoever finds an index corrupt makes it again, over what the newer build wrote.
#[test]
fn a_record_a_newer_build_wrote_is_no_corrupt_one() {
    let later = be_wasm_schema::encode(&LaterName {
        origin: [1; 16],
        kind: PartKind::Documents,
        shard: 1,
    })
    .unwrap();
    assert_eq!(PartName::from_bytes(&later), Err(Error::Newer("part name")));
    let cut = &later[..later.len() - 1];
    assert_eq!(
        PartName::from_bytes(cut),
        Err(Error::Corrupt("part name"))
    );
}

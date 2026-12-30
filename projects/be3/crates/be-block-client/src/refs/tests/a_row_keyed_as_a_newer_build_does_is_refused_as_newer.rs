use super::*;

/// A `PlaceKey` with a field added since.
#[derive(be_wasm_schema::Schema)]
#[schema(unfrozen)]
struct LaterPlaceKey {
    block: Uuid,
    place: u64,
    part: u64,
}

/// Read as this build's key, rows only the new field tells apart would be one, and the last read
/// would stand for them all.
#[test]
fn a_row_keyed_as_a_newer_build_does_is_refused_as_newer() {
    let block = Uuid::new_v4();
    let later = LaterPlaceKey {
        block,
        place: 4,
        part: 1,
    };
    let refused = |table, error: Option<StoreError>| {
        let error = error.unwrap_or_else(|| panic!("a {table:?} row is taken for this build's"));
        assert!(error.is_newer(), "{table:?}: {error}");
    };
    let edit = row!(Table::OpenEdit, &later, &());
    refused(edit.table, edit.key::<PlaceKey>().err());
    let head = row!(Table::Head, &place_key(block, 4), &());
    refused(head.table, head.key::<Uuid>().err());

    // So the scope does not open, rather than open without some of its edits.
    let head = CommitId::from_hash(Hash::from_bytes([3; 32]));
    let keyed = row!(Table::Head, &place_key(block, 4), &head);
    let scope = Scope {
        server: "server".to_owned(),
        account: Uuid::new_v4(),
        organization: Uuid::new_v4(),
    };
    refused(Table::Head, State::load(vec![keyed], &scope).err());
}

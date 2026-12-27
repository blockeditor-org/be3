use super::*;

#[test]
fn a_commit_of_a_kind_only_a_newer_build_knows_is_read_and_written_as_it_was() {
    #[derive(be_wasm_schema::Schema)]
    #[schema(unfrozen, closed)]
    enum Newer {
        Autosave,
        Bookmark(String),
        Merge,
        Import,
        Snapshot(String),
        Signed(String),
    }
    let bytes = be_wasm_schema::encode(&Newer::Signed("released".to_owned())).unwrap();
    let kind: CommitKind = be_wasm_schema::decode(&bytes).unwrap();
    assert!(matches!(kind, CommitKind::Other(_)));
    assert!(kind.is_pinned());
    assert_eq!(be_wasm_schema::encode(&kind).unwrap(), bytes);
}

use super::*;
use be_lib_parts::Manifest;

#[test]
fn a_commit_of_a_kind_only_a_newer_build_knows_is_counted_by_all_it_holds() {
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
    let signed = be_wasm_schema::encode(&Newer::Signed("x".repeat(1_000))).unwrap();
    let kind: CommitKind = be_wasm_schema::decode(&signed).unwrap();
    assert!(matches!(kind, CommitKind::Other(_)));
    let manifest = Manifest {
        content_type: CONTENT,
        root: None,
    };
    let plain = Commit::new(manifest, AUTHOR, 0);
    let newer = plain.clone().with_kind(kind);
    assert!(held(&newer) >= held(&plain) + 1_000);
}

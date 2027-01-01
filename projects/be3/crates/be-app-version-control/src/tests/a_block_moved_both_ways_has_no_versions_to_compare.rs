use super::*;

#[test]
fn a_block_moved_both_ways_has_no_versions_to_compare() {
    let note = Uuid::from_u128(9);
    let state = Checkout {
        branch: "main".into(),
        conflicts: [CheckoutConflict {
            block: note,
            content_type: TEXT,
            kind: ConflictKind::Placement,
            base: None,
            ours: None,
            theirs: None,
        }]
        .into_iter()
        .collect(),
        ..Checkout::default()
    };
    let status = VersionStatus {
        branches: branches(),
        behind: true,
        ..VersionStatus::default()
    };
    let mut editor = checkout(state, status);
    name_texts(&mut editor, &[(9, "Floor plans")]);
    editor.snapshot_looks("a_block_moved_both_ways");
}

use super::*;

#[test]
fn a_conflict_is_resolved_by_taking_a_side() {
    let note = Uuid::from_u128(9);
    let state = Checkout {
        branch: "main".into(),
        conflicts: [CheckoutConflict {
            block: note,
            content_type: TEXT,
            kind: ConflictKind::Content,
            base: Some(Uuid::from_u128(10).into()),
            ours: Some(Uuid::from_u128(11).into()),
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
    name_texts(
        &mut editor,
        &[(9, "Floor plans"), (10, "Floor plan"), (11, "Floor plans")],
    );
    editor.snapshot("a_conflict_is_resolved_by_taking_a_side");

    editor.click(format!("checkout.theirs.{note}"));

    assert_eq!(
        editor.take_block_commands(),
        vec![(
            own(&editor),
            BlockCommand::Version(VersionCommand::Resolve {
                block_id: note,
                take: ConflictSide::Theirs,
            })
        )]
    );

    editor.snapshot_looks("a_conflict_is_resolved");
}

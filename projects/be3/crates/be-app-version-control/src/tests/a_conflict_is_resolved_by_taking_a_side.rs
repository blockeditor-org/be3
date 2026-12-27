use super::*;
use be_sdk_beui::beui::Vec2;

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
            theirs: Some(Uuid::from_u128(12).into()),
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
    editor.snapshot("a_conflict_is_resolved_by_taking_a_side");

    editor.click(format!("checkout.theirs.{note}"));

    assert_eq!(
        editor.take_block_commands(),
        vec![(
            own(&editor),
            BlockCommand::Version(VersionCommand::Resolve {
                block_id: note.into_bytes(),
                take: ConflictSide::Theirs,
            })
        )]
    );

    editor.set_size(Vec2::new(390.0, 720.0));
    editor.snapshot("a_conflict_is_resolved_on_a_phone");
}

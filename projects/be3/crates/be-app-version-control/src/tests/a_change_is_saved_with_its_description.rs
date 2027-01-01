use super::*;

#[test]
fn a_change_is_saved_with_its_description() {
    let note = Uuid::from_u128(9);
    let status = VersionStatus {
        branches: branches(),
        changes: [
            (note, "Note", VersionChangeKind::Modified),
            (Uuid::from_u128(8), "Old note", VersionChangeKind::Removed),
        ]
        .map(|(block_id, name, kind)| VersionChange {
            block_id,
            block_type: TEXT,
            name: Some(name.into()),
            kind,
        })
        .into(),
        working: Some(working()),
        log: history(),
        ..VersionStatus::default()
    };
    let state = Checkout {
        branch: "main".into(),
        ..Checkout::default()
    };
    let mut editor = checkout(state, status);
    name_texts(&mut editor, &[(9, "Note")]);

    editor.click("checkout.description");
    editor.type_text("Say more");
    editor.click("checkout.save");

    assert_eq!(
        editor.take_block_commands(),
        vec![(
            own(&editor),
            BlockCommand::Version(VersionCommand::Finish {
                description: "Say more".into()
            })
        )]
    );
    editor.snapshot("a_change_is_saved_with_its_description");
}

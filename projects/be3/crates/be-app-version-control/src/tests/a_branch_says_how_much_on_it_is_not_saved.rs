use super::*;

/// Edits stay on their branch when another is shown: the list says which branches have some, and
/// keeps one whose branch is gone, which there is no version to combine from, but which can be
/// thrown away.
#[test]
fn a_branch_says_how_much_on_it_is_not_saved() {
    let branch = |name: &str, head, unsaved| VersionBranch {
        name: name.into(),
        head,
        unsaved,
    };
    let status = VersionStatus {
        branches: vec![
            branch("draft", Some([8; 32]), 3),
            branch("main", Some([7; 32]), 0),
            branch("trial", Some([6; 32]), 1),
            branch("old idea", None, 2),
        ],
        working: Some(working()),
        ..VersionStatus::default()
    };
    let state = Checkout {
        branch: "main".into(),
        ..Checkout::default()
    };
    let mut editor = checkout(state, status);

    editor.snapshot("a_branch_says_how_much_on_it_is_not_saved");
    editor.snapshot_looks("the_branches_of_a_checkout");
    for (branch, left) in [
        ("draft", "3 changed files not saved as a version"),
        ("trial", "1 changed file not saved as a version"),
    ] {
        assert!(
            editor
                .label(&format!("checkout.branch.{branch}"))
                .contains(left)
        );
    }
    assert!(editor.shown("checkout.merge.draft"));
    assert!(!editor.shown("checkout.merge.old idea"));
    assert!(!editor.shown("checkout.discard.draft"));

    let branch = || "old idea".to_owned();
    for (button, command) in [
        ("switch", VersionCommand::Switch { branch: branch() }),
        ("discard", VersionCommand::Discard { branch: branch() }),
    ] {
        editor.click(&format!("checkout.{button}.old idea"));
        assert_eq!(
            editor.take_block_commands(),
            vec![(own(&editor), BlockCommand::Version(command))]
        );
    }
}

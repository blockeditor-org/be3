use super::*;
use be_block_commit::CommitId;
use be_block_repository::Written;
use be_lib_parts::Hash;

/// A checkout whose blocks are still to be written as the branch it shows can be told to show
/// another, and says what stopped the writing as it is tried again.
#[test]
fn a_move_not_done_says_what_stops_it_and_holds_up_no_button() {
    let branch = |name: &str| VersionBranch {
        name: name.into(),
        head: Some([7; 32]),
        unsaved: 0,
    };
    let status = VersionStatus {
        branches: vec![branch("draft"), branch("main")],
        working: Some(working()),
        ..VersionStatus::default()
    };
    let state = Checkout {
        branch: "main".into(),
        written: Written {
            over: vec![CommitId::from_hash(Hash::of(b"draft"))],
            ..Written::default()
        },
        ..Checkout::default()
    };
    let mut editor = checkout(state.clone(), status.clone());
    editor.snapshot("a_move_not_done_holds_up_no_button");
    editor.click("checkout.switch.draft");
    let branch = "draft".to_owned();
    assert_eq!(
        editor.take_block_commands(),
        vec![(
            own(&editor),
            BlockCommand::Version(VersionCommand::Switch { branch })
        )]
    );

    let stopped = VersionStatus {
        busy: true,
        error: Some("The connection is gone.".into()),
        ..status
    };
    let mut editor = checkout(state, stopped);
    editor.snapshot("a_move_not_done_says_what_stops_it");
}

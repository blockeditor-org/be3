use super::*;

use be_block_content::ChildChange;
use be_block_graph::BlockParent;
use be_block_repository::MAIN_BRANCH;
use be_sdk_api::VersionCommand;
use be_type_workspace::{FolderContent, WorkspaceContent};

/// A note added on a branch is found by what it says while that branch is shown, and not while
/// another is, which lacks it.
#[test]
fn a_text_a_branch_lacks_is_not_found_while_that_is_shown() {
    let harness = Harness::start();
    harness.connect();
    let workspace = Uuid::new_v4();
    let named = be_block_content::BlockMetadata::named("Team");
    let of = WorkspaceContent::CONTENT_TYPE;
    create(workspace, of, BlockParent::Root, named, None, false);
    let versioned = start_versioning_in(BlockParent::Block(workspace), "apples\n");
    let (checkout, folder) = (versioned.checkout, versioned.folder);
    let listing = ChildChange::Add(checkout);
    assert!(made(change_child(workspace, of, listing)));
    let show = |command| {
        version(checkout, command);
        wait_until("shows the branch", |shared| settled(shared, checkout));
        let error = with_shared(|shared| version_status(shared, checkout)?.error.clone());
        assert_eq!(error.flatten(), None);
    };
    let name = "draft".to_owned();
    show(VersionCommand::CreateBranch { name });
    let note = Uuid::new_v4();
    create(
        note,
        be_type_text::TextContent::CONTENT_TYPE,
        BlockParent::Block(folder),
        be_block_content::BlockMetadata::named("Added"),
        Some(be_type_text::TextBlock::of("plums\n").written()),
        false,
    );
    let listing = ChildChange::Add(note);
    let of = FolderContent::CONTENT_TYPE;
    assert!(made(change_child(folder, of, listing)));
    flush_and_send();
    finds_text("apples", &[versioned.note]);
    finds_text("plums", &[note]);
    let branch = MAIN_BRANCH.to_owned();
    show(VersionCommand::Switch { branch });
    finds_text("plums", &[]);
    let branch = "draft".to_owned();
    show(VersionCommand::Switch { branch });
    finds_text("plums", &[note]);
}

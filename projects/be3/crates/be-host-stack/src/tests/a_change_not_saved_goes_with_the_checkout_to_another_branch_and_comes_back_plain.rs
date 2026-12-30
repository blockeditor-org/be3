use super::*;

use be_block_content::ChildChange;
use be_sdk_api::VersionCommand;

/// Edits not saved yet go along as a checkout moves to another branch. One of a note that branch
/// does not have, and one of a line it has otherwise, are conflicts there and read as they were
/// typed again back on their own.
#[test]
fn a_change_not_saved_goes_with_the_checkout_to_another_branch_and_comes_back_plain() {
    let harness = Harness::start();
    harness.connect();
    let versioned = start_versioning("hello\n");
    let checkout = versioned.checkout;
    show_version(checkout, be_block_repository::CheckoutContent::CONTENT_TYPE);
    open(versioned.note, be_type_text::TextContent::CONTENT_TYPE);
    wait_until("opened the note", |shared| {
        text_of(shared, versioned.note).is_some() && settled(shared, checkout)
    });
    let name = "draft".to_owned();
    version_done(checkout, VersionCommand::CreateBranch { name });
    let added = Uuid::new_v4();
    create(
        added,
        be_type_text::TextContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Block(versioned.folder),
        be_block_content::BlockMetadata::named("Added"),
        Some(be_type_text::TextBlock::of("new\n").written()),
        false,
    );
    assert!(made(change_child(
        versioned.folder,
        be_type_workspace::FolderContent::CONTENT_TYPE,
        ChildChange::Add(added),
    )));
    type_text(versioned.note, 5, " there");
    flush_and_send();
    let description = "On the draft".to_owned();
    version_done(checkout, VersionCommand::Finish { description });
    open(added, be_type_text::TextContent::CONTENT_TYPE);
    wait_until("opened the note added", |shared| {
        text_of(shared, added).is_some()
    });

    type_text(added, 0, "Oh\n");
    type_text(versioned.note, 11, ", you");
    flush_and_send();
    let conflicts = || {
        with_shared(|shared| checkout_state(shared, checkout).map(|state| state.conflicts.len()))
    };
    for (branch, conflicted) in [
        (be_block_repository::MAIN_BRANCH, 2),
        ("draft", 0),
        (be_block_repository::MAIN_BRANCH, 2),
        ("draft", 0),
    ] {
        let branch = branch.to_owned();
        version_done(checkout, VersionCommand::Switch { branch });
        flush_and_send();
        assert_eq!(conflicts().flatten(), Some(conflicted));
    }
    wait_until("showed both edits as typed", |shared| {
        text_of(shared, added).as_deref() == Some("Oh\nnew\n")
            && text_of(shared, versioned.note).as_deref() == Some("hello there, you\n")
    });
}

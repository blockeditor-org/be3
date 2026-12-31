use super::*;

use be_block_content::ChildChange;
use be_block_graph::BlockParent;
use be_block_repository::{CheckoutContent, MAIN_BRANCH};
use be_sdk_api::VersionCommand;
use be_type_text::{TextBlock, TextContent};
use be_type_workspace::FolderContent;

/// What an open file last told its head was may be older than what its note was moved away with:
/// nobody edited that.
#[test]
fn an_older_head_of_a_note_a_branch_lacks_lists_it_nowhere() {
    let harness = Harness::start();
    harness.connect();
    let versioned = start_versioning("apples\n");
    let (checkout, folder) = (versioned.checkout, versioned.folder);
    show_version(checkout, CheckoutContent::CONTENT_TYPE);
    let to = |branch: &str, command| {
        version(checkout, command);
        wait_until("shows the branch", |shared| {
            settled(shared, checkout)
                && checkout_state(shared, checkout).is_some_and(|state| state.branch == branch)
        });
        let error = with_shared(|shared| version_status(shared, checkout)?.error.clone());
        assert_eq!(error.flatten(), None);
    };
    let name = "draft".to_owned();
    to("draft", VersionCommand::CreateBranch { name });
    let note = Uuid::new_v4();
    let named = be_block_content::BlockMetadata::named("Added");
    let content = Some(TextBlock::of("plums\n").written());
    let within = BlockParent::Block(folder);
    create(
        note,
        TextContent::CONTENT_TYPE,
        within,
        named,
        content,
        false,
    );
    let listing = ChildChange::Add(note);
    assert!(made(change_child(
        folder,
        FolderContent::CONTENT_TYPE,
        listing
    )));
    flush_and_send();
    let older = node(note).unwrap().head;
    hold(note, TextContent::CONTENT_TYPE);
    wait_until("opened the note", |shared| text_of(shared, note).is_some());
    type_text(note, 0, "ripe ");
    flush_and_send();
    assert_ne!(node(note).unwrap().head, older);
    close(note);
    let branch = MAIN_BRANCH.to_owned();
    to(MAIN_BRANCH, VersionCommand::Switch { branch });
    assert_ne!(node(note).unwrap().head, older);
    with_shared_mut(|shared| shared.graph.report_head(note, older));
    let name = "third".to_owned();
    to("third", VersionCommand::CreateBranch { name });
    let parent = with_shared(|shared| shared.graph.get(note)?.parent).flatten();
    assert_eq!(parent, Some(BlockParent::Block(checkout)));
}

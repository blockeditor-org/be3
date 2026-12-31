use super::*;

use be_block_content::ChildChange;
use be_block_graph::BlockParent;
use be_block_repository::{CheckoutContent, MAIN_BRANCH};
use be_sdk_api::VersionCommand;
use be_type_text::TextContent;
use be_type_workspace::FolderContent;

/// A note without content cannot be made empty again: what one branch wrote in it stays as another
/// is shown, which counts it as changed and has it in its next version.
#[test]
fn words_shown_on_a_branch_that_has_the_note_empty_are_its_change() {
    let harness = Harness::start();
    harness.connect();
    let versioned = start_versioning("apples\n");
    let (checkout, folder) = (versioned.checkout, versioned.folder);
    show_version(checkout, CheckoutContent::CONTENT_TYPE);
    hold(folder, FolderContent::CONTENT_TYPE);
    let run = |command: VersionCommand, branch: &str| {
        version(checkout, command);
        wait_until("shows the branch", |shared| {
            settled(shared, checkout)
                && checkout_state(shared, checkout).is_some_and(|state| state.branch == branch)
        });
        let error = with_shared(|shared| version_status(shared, checkout)?.error.clone());
        assert_eq!(error.flatten(), None);
        flush_and_send();
    };
    let to = |branch: &str| {
        let step = branch.to_owned();
        run(VersionCommand::Switch { branch: step }, branch);
    };
    let finish = |branch: &str| {
        let changed = |shared: &Shared| {
            version_status(shared, checkout).is_some_and(|status| !status.changes.is_empty())
        };
        wait_until("has something to save", changed);
        let description = "saved".to_owned();
        run(VersionCommand::Finish { description }, branch);
        wait_until("saved it", |shared| !changed(shared));
    };
    let note = runtime().block_on(async {
        let other = harness.outside_peer().await;
        let within = BlockParent::Block(folder);
        other.create::<TextContent>(within).await.unwrap()
    });
    wait_until("heard of the note", |shared| {
        shared.graph.get(note).is_some()
    });
    let listing = ChildChange::Add(note);
    assert!(made(change_child(
        folder,
        FolderContent::CONTENT_TYPE,
        listing
    )));
    flush_and_send();
    finish(MAIN_BRANCH);
    let name = "draft".to_owned();
    run(VersionCommand::CreateBranch { name }, "draft");
    to(MAIN_BRANCH);
    hold(note, TextContent::CONTENT_TYPE);
    wait_until("opened the note", |shared| text_of(shared, note).is_some());
    type_text(note, 0, "plums");
    flush_and_send();
    finish(MAIN_BRANCH);

    to("draft");
    let shown = with_shared(|shared| text_of(shared, note)).flatten();
    assert_eq!(shown.as_deref(), Some("plums"));
    finish("draft");
}

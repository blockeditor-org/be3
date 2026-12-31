use super::*;

use be_block_content::ChildChange;
use be_block_graph::BlockParent;
use be_block_repository::{CheckoutContent, MAIN_BRANCH};
use be_sdk_api::VersionCommand;
use be_type_text::TextContent;
use be_type_workspace::FolderContent;

/// A note another program made has no content until something is typed in it. It is there again once
/// its branch is, and typed in while another is shown, it is listed there.
#[test]
fn a_note_with_nothing_in_it_goes_and_comes_with_its_branch() {
    let harness = Harness::start();
    harness.connect();
    let versioned = start_versioning("apples\n");
    let (checkout, folder, first) = (versioned.checkout, versioned.folder, versioned.note);
    show_version(checkout, CheckoutContent::CONTENT_TYPE);
    hold(folder, FolderContent::CONTENT_TYPE);
    let shows = |notes: &[Uuid]| {
        wait_until(&format!("shows {notes:?}"), |shared| {
            let held = shared.blocks.get(&folder);
            let listed = held.and_then(|held| FolderContent::decode(held.bytes()).ok());
            settled(shared, checkout) && listed.is_some_and(|held| held.root().blocks() == notes)
        });
        let error = with_shared(|shared| version_status(shared, checkout)?.error.clone());
        assert_eq!(error.flatten(), None);
        flush_and_send();
    };
    let to = |branch: &str| {
        let step = branch.to_owned();
        version(checkout, VersionCommand::Switch { branch: step });
        wait_until("shows the branch", |shared| {
            checkout_state(shared, checkout).is_some_and(|state| state.branch == branch)
        });
    };
    let name = "draft".to_owned();
    version(checkout, VersionCommand::CreateBranch { name });
    let within = BlockParent::Block(folder);
    let note = runtime().block_on(async {
        let other = harness.outside_peer().await;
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
    shows(&[first, note]);
    assert_eq!(node(note).unwrap().head, None);
    to(MAIN_BRANCH);
    shows(&[first]);
    let parent = || with_shared(|shared| shared.graph.get(note)?.parent).flatten();
    assert_eq!(parent(), Some(BlockParent::Block(checkout)));
    to("draft");
    shows(&[first, note]);
    assert_eq!(parent(), Some(BlockParent::Block(folder)));

    to(MAIN_BRANCH);
    shows(&[first]);
    hold(note, TextContent::CONTENT_TYPE);
    wait_until("opened the note", |shared| text_of(shared, note).is_some());
    type_text(note, 0, "plums");
    flush_and_send();
    shows(&[first, note]);
}

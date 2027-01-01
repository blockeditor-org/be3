use super::*;

use be_block_repository::{Checkout, CheckoutContent, MAIN_BRANCH, Written};
use be_sdk_api::VersionCommand;

/// This device writes a move to the draft, and can't write a note, which somebody moved to where
/// this account sees nothing. They moved the checkout back to main as well: what this one wrote
/// until then may be the draft's, so the checkout says that the blocks are to be written again.
#[test]
fn a_move_that_fails_after_the_next_leaves_the_blocks_to_be_written_again() {
    let harness = Harness::start();
    let sharer = sharer(&harness);
    let folder = folder_shared_by(&sharer, harness.account);
    let place = be_block_graph::BlockParent::Block(folder);
    let versioned = start_versioning_in(place, "hello\n");
    let checkout = versioned.checkout;
    show_version(checkout, CheckoutContent::CONTENT_TYPE);
    let note = sharer.runtime.block_on(async {
        let place = be_block_graph::BlockParent::Block(versioned.folder);
        let note = sharer.peer.create::<be_type_text::TextContent>(place).await;
        let note = note.expect("they make a note");
        let text = be_type_text::TextBlock::of("theirs\n");
        let saved = sharer.peer.save(note, &text, None).await;
        saved.expect("it is saved");
        note
    });
    wait_until("heard of the note", |shared| {
        shared.graph.get(note).is_some_and(|node| !node.locked)
    });
    assert!(made(change_child(
        versioned.folder,
        be_type_workspace::FolderContent::CONTENT_TYPE,
        be_block_content::ChildChange::Add(note)
    )));
    hold(note, be_type_text::TextContent::CONTENT_TYPE);
    flush_and_send();
    let description = "Their note".to_owned();
    version(checkout, VersionCommand::Finish { description });
    wait_until("saved a version with the note", |shared| {
        settled(shared, checkout)
            && version_status(shared, checkout)
                .is_some_and(|status| status.log.len() == 2 && status.changes.is_empty())
    });
    let on = |branch: &str| {
        wait_until(&format!("shows {branch}"), |shared| {
            settled(shared, checkout)
                && checkout_state(shared, checkout).is_some_and(|state| state.branch == branch)
        });
    };
    let to = |branch: &str| {
        let branch = branch.to_owned();
        version(checkout, VersionCommand::Switch { branch });
    };
    let name = "draft".to_owned();
    version(checkout, VersionCommand::CreateBranch { name });
    on("draft");
    type_text(note, 5, " there");
    flush_and_send();
    to(MAIN_BRANCH);
    on(MAIN_BRANCH);
    flush_and_send();

    let (reached, held) = tokio::sync::oneshot::channel();
    let (go, gone) = tokio::sync::oneshot::channel();
    crate::hold_next_version_write((reached, gone));
    to("draft");
    assert_eq!(held.blocking_recv(), Ok(note), "the move writes the note");
    let (draft, head) = sharer.runtime.block_on(async {
        let peer = &sharer.peer;
        let away = peer
            .set_parent(note, be_block_graph::BlockParent::Root)
            .await;
        away.expect("the note is moved");
        let head = peer.remote_head(checkout).await.expect("the head is read");
        let content = peer.open::<CheckoutContent>(checkout).await;
        let state = content.expect("it opens").expect("it has content").root();
        let draft = state.working().expect("the draft has a change");
        let state = Checkout {
            branch: MAIN_BRANCH.to_owned(),
            written: Written {
                turn: Uuid::now_v7(),
                over: Vec::new(),
            },
            ..state
        };
        let content = CheckoutContent::new(&state);
        let saved = peer.save(checkout, &content, head);
        let saved = saved.await.expect("the checkout is saved");
        let head = saved.published().expect("nothing else moved it");
        (draft, head)
    });
    wait_until("heard of that", |shared| {
        let node = shared.graph.get(checkout);
        node.is_some_and(|node| node.head == Some(head))
    });
    go.send(()).expect("the write waits");
    wait_until("says that the blocks are to be written again", |shared| {
        checkout_state(shared, checkout)
            .is_some_and(|state| state.branch == MAIN_BRANCH && state.written.over == [draft])
    });
}

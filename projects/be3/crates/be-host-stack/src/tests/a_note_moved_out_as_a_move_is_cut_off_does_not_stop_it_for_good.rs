use super::*;

use be_block_repository::{CheckoutContent, MAIN_BRANCH};
use be_sdk_api::VersionCommand;

/// Another device moves a note out of the checkout while a move to another branch writes it, and this one
/// stops: the move is finished with a note of the branch's own, and one back works too.
#[test]
fn a_note_moved_out_as_a_move_is_cut_off_does_not_stop_it_for_good() {
    let harness = Harness::start();
    harness.connect();
    let versioned = start_versioning("hello\n");
    let (checkout, note) = (versioned.checkout, versioned.note);
    let shows = |branch: &str, text: &str| {
        wait_until(&format!("shows {branch}"), |shared| {
            let folder = shared.graph.subtree(versioned.folder);
            settled(shared, checkout)
                && checkout_state(shared, checkout).is_some_and(|state| state.branch == branch)
                && folder.iter().any(|block| {
                    let peer = shared.graph.get(*block).and_then(|node| node.head);
                    peer.is_some() && text_of(shared, *block).as_deref() == Some(text)
                })
        });
        let error = with_shared(|shared| version_status(shared, checkout)?.error.clone());
        assert_eq!(error.flatten(), None);
    };
    let open = || {
        show_version(checkout, CheckoutContent::CONTENT_TYPE);
        for block in [note, copy_of(note, checkout)] {
            hold(block, be_type_text::TextContent::CONTENT_TYPE);
        }
    };
    open();
    let name = "draft".to_owned();
    version(checkout, VersionCommand::CreateBranch { name });
    shows("draft", "hello\n");
    type_text(note, 5, " there");
    flush_and_send();

    let (reached, held) = tokio::sync::oneshot::channel();
    let (go, gone) = tokio::sync::oneshot::channel();
    crate::hold_next_version_write((reached, gone));
    let branch = MAIN_BRANCH.to_owned();
    version(checkout, VersionCommand::Switch { branch });
    held.blocking_recv().expect("the move writes the note");
    runtime().block_on(async {
        let peer = harness.outside_peer().await;
        let root = be_block_graph::BlockParent::Root;
        let moved = peer.set_parent(note, root).await;
        moved.expect("another device moves the note out");
    });
    wait_until("heard of that", |shared| {
        let node = shared.graph.get(note);
        node.is_none_or(|node| node.parent == Some(be_block_graph::BlockParent::Root))
    });
    kill();
    drop(go);
    harness.connect();
    open();
    shows(MAIN_BRANCH, "hello\n");
    let branch = "draft".to_owned();
    version(checkout, VersionCommand::Switch { branch });
    shows("draft", "hello there\n");
}

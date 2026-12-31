use super::*;

use be_block_repository::{Checkout, CheckoutContent, MAIN_BRANCH, Written};
use be_sdk_api::VersionCommand;

/// This device writes a move to the draft, and can't write a note. Another moved the checkout back
/// to main meanwhile: what this one wrote until then may be the draft's, so the checkout says that
/// the blocks are to be written again.
#[test]
fn a_move_that_fails_after_the_next_leaves_the_blocks_to_be_written_again() {
    let harness = Harness::start();
    harness.connect();
    let versioned = start_versioning("hello\n");
    let (checkout, note) = (versioned.checkout, versioned.note);
    show_version(checkout, CheckoutContent::CONTENT_TYPE);
    hold(note, be_type_text::TextContent::CONTENT_TYPE);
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
    held.blocking_recv().expect("the move writes the note");
    let draft = runtime().block_on(async {
        let peer = harness.outside_peer().await;
        let head = peer.remote_head(note).await.expect("the head is read");
        let text = be_type_text::TextContent::CONTENT_TYPE;
        let unread = peer.write_content(note, text, &b"no text"[..]).await;
        let unread = unread.expect("the content is put");
        let write = be_block_client::Write::written(unread, head);
        let saved = peer.write(note, write).await.expect("it is saved");
        saved.published().expect("nothing else moved it");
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
        saved.published().expect("nothing else moved it");
        draft
    });
    go.send(()).expect("the write waits");
    wait_until("says that the blocks are to be written again", |shared| {
        checkout_state(shared, checkout)
            .is_some_and(|state| state.branch == MAIN_BRANCH && state.written.over == [draft])
    });
}

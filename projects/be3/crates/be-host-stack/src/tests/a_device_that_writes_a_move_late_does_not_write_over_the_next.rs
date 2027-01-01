use super::*;

use be_block_repository::{Checkout, CheckoutContent, MAIN_BRANCH, Written};
use be_sdk_api::VersionCommand;

/// This device writes the note as the checkout moves to the draft. Another has finished that move
/// by then, and one back to main: the note reads as main's, not as the draft's.
#[test]
fn a_device_that_writes_a_move_late_does_not_write_over_the_next() {
    let harness = Harness::start();
    harness.connect();
    let versioned = start_versioning("hello\n");
    let (checkout, note) = (versioned.checkout, versioned.note);
    show_version(checkout, CheckoutContent::CONTENT_TYPE);
    hold(note, be_type_text::TextContent::CONTENT_TYPE);
    let on = |branch: &str, text: &str| {
        wait_until(&format!("shows {branch}"), |shared| {
            settled(shared, checkout)
                && checkout_state(shared, checkout).is_some_and(|state| state.branch == branch)
                && text_of(shared, note).as_deref() == Some(text)
        });
    };
    let to = |branch: &str| {
        let branch = branch.to_owned();
        version(checkout, VersionCommand::Switch { branch });
    };
    let name = "draft".to_owned();
    version(checkout, VersionCommand::CreateBranch { name });
    on("draft", "hello\n");
    type_text(note, 5, " there");
    flush_and_send();
    to(MAIN_BRANCH);
    on(MAIN_BRANCH, "hello\n");
    flush_and_send();

    let (reached, held) = tokio::sync::oneshot::channel();
    let (go, gone) = tokio::sync::oneshot::channel();
    crate::hold_next_version_write((reached, gone));
    to("draft");
    held.blocking_recv().expect("the move writes the note");
    runtime().block_on(async {
        let peer = harness.outside_peer().await;
        for text in ["hello there\n", "hello\n"] {
            let head = peer.remote_head(note).await.expect("the head is read");
            let text = be_type_text::TextBlock::of(text);
            let saved = peer.save(note, &text, head).await.expect("it is saved");
            saved.published().expect("nothing else moved it");
        }
        let head = peer.remote_head(checkout).await.expect("the head is read");
        let content = peer.open::<CheckoutContent>(checkout).await;
        let state = content.expect("it opens").expect("it has content").root();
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
    });
    go.send(()).expect("the write waits");
    flush_and_send();
    on(MAIN_BRANCH, "hello\n");
    // The late write may land after the move shows as done, and is then written over in turn: the
    // note is as the checkout left it only at the head the checkout knows.
    wait_until("main has the note as it was saved", |shared| {
        let written = checkout_state(shared, checkout)
            .filter(|state| !state.unwritten())
            .and_then(|state| state.clean.get(&note).copied());
        let head = shared.graph.get(note).map(|node| node.head);
        written.is_some()
            && written == head
            && version_status(shared, checkout).is_some_and(|status| status.changes.is_empty())
    });
    on(MAIN_BRANCH, "hello\n");
    to("draft");
    on("draft", "hello there\n");
}

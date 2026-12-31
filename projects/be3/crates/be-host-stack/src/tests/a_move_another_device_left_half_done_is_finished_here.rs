use super::*;

use be_block_repository::{Checkout, CheckoutContent, MAIN_BRANCH, Written};
use be_sdk_api::VersionCommand;

/// Another device had the checkout show another branch and stopped before it wrote a block. This
/// one, which shows the checkout, says that it is busy, finishes the move, and is not any more.
#[test]
fn a_move_another_device_left_half_done_is_finished_here() {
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
    let name = "draft".to_owned();
    version(checkout, VersionCommand::CreateBranch { name });
    on("draft", "hello\n");
    type_text(note, 5, " there");
    flush_and_send();
    let branch = MAIN_BRANCH.to_owned();
    version(checkout, VersionCommand::Switch { branch });
    on(MAIN_BRANCH, "hello\n");

    runtime().block_on(async {
        let peer = harness.outside_peer().await;
        let head = peer.remote_head(checkout).await.expect("the head is read");
        let content = peer.open::<CheckoutContent>(checkout).await;
        let state = content.expect("it opens").expect("it has content").root();
        let state = Checkout {
            branch: "draft".to_owned(),
            written: Written {
                turn: Uuid::now_v7(),
                over: state.working().into_iter().collect(),
                since: peer.commit_time(None),
            },
            ..state
        };
        peer.save(checkout, &CheckoutContent::new(&state), head)
            .await
            .expect("the checkout is saved")
            .published()
            .expect("nothing else moved it");
    });
    wait_until("says that it is busy", |shared| {
        version_status(shared, checkout).is_some_and(|status| status.busy)
    });
    on("draft", "hello there\n");
}

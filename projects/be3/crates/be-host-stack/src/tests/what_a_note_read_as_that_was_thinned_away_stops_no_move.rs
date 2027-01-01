use super::*;

use be_block_commit::CommitId;
use be_block_repository::{Checkout, CheckoutContent, MAIN_BRANCH, Written};
use be_sdk_api::VersionCommand;

/// The checkout names the commit its note was last written as, which was thinned out of the note's
/// history since. The branch shown before tells what it read as: a move that another device left
/// half done is finished.
#[test]
fn what_a_note_read_as_that_was_thinned_away_stops_no_move() {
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
        let error = with_shared(|shared| version_status(shared, checkout)?.error.clone());
        assert_eq!(error.flatten(), None);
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
        let gone = CommitId::from_hash(be_lib_parts::Hash::of(b"thinned away"));
        let clean = state.clean.iter().map(|(block, was)| (*block, *was));
        let state = Checkout {
            branch: "draft".to_owned(),
            written: Written {
                turn: Uuid::now_v7(),
                over: state.working().into_iter().collect(),
            },
            clean: clean.chain([(note, Some(gone))]).collect(),
            ..state
        };
        let content = CheckoutContent::new(&state);
        let saved = peer.save(checkout, &content, head);
        let saved = saved.await.expect("the checkout is saved");
        saved.published().expect("nothing else moved it");
    });
    on("draft", "hello there\n");
}

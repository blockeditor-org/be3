use super::*;

use be_block_repository::{CheckoutContent, MAIN_BRANCH};
use be_sdk_api::VersionCommand;

/// Two devices that sealed one change apart keep both (`Checkout::merge_in`). While the second
/// holds what the first does it is no row of its own, and as soon as they differ it is.
#[test]
fn a_change_kept_beside_one_that_holds_the_same_is_not_listed() {
    let harness = Harness::start();
    harness.connect();
    let versioned = start_versioning("hello\n");
    let (checkout, note) = (versioned.checkout, versioned.note);
    show_version(checkout, CheckoutContent::CONTENT_TYPE);
    hold(note, be_type_text::TextContent::CONTENT_TYPE);
    wait_until("opened the note", |shared| {
        text_of(shared, note).is_some() && settled(shared, checkout)
    });
    // Each branch listed, and how many files on it are changed.
    let lists = |told: &str, rows: &[(&str, u32)]| {
        wait_until(told, |shared| {
            settled(shared, checkout)
                && version_status(shared, checkout).is_some_and(|status| {
                    let listed = status.branches.iter();
                    let listed = listed.map(|row| (row.name.as_str(), row.unsaved));
                    status.error.is_none() && listed.collect::<Vec<_>>() == rows
                })
        });
    };
    let edit_draft = |text: &str| {
        type_text(note, 5, text);
        flush_and_send();
        let branch = MAIN_BRANCH.to_owned();
        version(checkout, VersionCommand::Switch { branch });
        wait_until("sealed the draft and moved to main", |shared| {
            settled(shared, checkout) && text_of(shared, note).as_deref() == Some("hello\n")
        });
    };
    let name = "draft".to_owned();
    version(checkout, VersionCommand::CreateBranch { name });
    lists("made the branch", &[("draft", 0), (MAIN_BRANCH, 0)]);
    edit_draft(" there");

    runtime().block_on(async {
        let peer = harness.outside_peer().await;
        let head = peer.remote_head(checkout).await.expect("the head is read");
        let content = peer.open::<CheckoutContent>(checkout).await;
        let mut state = content.expect("it opens").expect("it has content").root();
        state.set_change("draft-2", state.change("draft"));
        peer.save(checkout, &CheckoutContent::new(&state), head)
            .await
            .expect("the checkout is saved")
            .published()
            .expect("nothing else moved it");
    });
    wait_until("heard of the second", |shared| {
        checkout_state(shared, checkout).is_some_and(|state| state.change("draft-2").is_some())
    });
    lists("lists one", &[("draft", 1), (MAIN_BRANCH, 0)]);

    let branch = "draft".to_owned();
    version(checkout, VersionCommand::Switch { branch });
    wait_until("moved to the draft", |shared| {
        settled(shared, checkout) && text_of(shared, note).as_deref() == Some("hello there\n")
    });
    edit_draft(" again");
    let both = [("draft", 1), (MAIN_BRANCH, 0), ("draft-2", 1)];
    lists("lists both", &both);
}

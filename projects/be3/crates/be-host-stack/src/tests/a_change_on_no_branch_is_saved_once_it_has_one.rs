use super::*;

use be_block_repository::{CheckoutContent, MAIN_BRANCH, apart};
use be_sdk_api::VersionCommand;

/// A change two devices rewrote apart is kept beside the branch's, under a name no branch may have:
/// saving it asks for a branch, and does once it is on one.
#[test]
fn a_change_on_no_branch_is_saved_once_it_has_one() {
    let harness = Harness::start();
    harness.connect();
    let versioned = start_versioning("hello\n");
    let checkout = versioned.checkout;
    show_version(checkout, CheckoutContent::CONTENT_TYPE);
    show_version(
        versioned.repository,
        be_block_repository::RepositoryContent::CONTENT_TYPE,
    );
    hold(versioned.note, be_type_text::TextContent::CONTENT_TYPE);
    type_text(versioned.note, 5, " there");
    flush_and_send();
    wait_until("lists the edit", |shared| {
        settled(shared, checkout)
            && version_status(shared, checkout).is_some_and(|status| status.changes.len() == 1)
    });
    let state = with_shared(|shared| checkout_state(shared, checkout)).flatten();
    let mut state = state.expect("the checkout is open");
    let change = state.working().expect("it has a change");
    let beside = apart(MAIN_BRANCH, change);
    state.move_change(MAIN_BRANCH, &beside);
    runtime().block_on(async {
        let peer = harness.outside_peer().await;
        let head = peer.remote_head(checkout).await.expect("the head is read");
        let content = CheckoutContent::new(&state);
        let saved = peer.save(checkout, &content, head).await;
        let saved = saved.expect("the checkout is saved");
        saved.published().expect("nothing else moved it");
    });
    wait_until("shows the change beside main", |shared| {
        settled(shared, checkout)
            && checkout_state(shared, checkout).is_some_and(|state| state.branch == beside)
    });

    let finish = || {
        let description = "Saved".to_owned();
        version(checkout, VersionCommand::Finish { description });
    };
    finish();
    wait_until("asks for a branch", |shared| {
        settled(shared, checkout)
            && version_status(shared, checkout).is_some_and(|status| {
                status.error.as_deref()
                    == Some("This change is on no branch. Make one for it first.")
            })
    });
    let name = "draft".to_owned();
    version(checkout, VersionCommand::CreateBranch { name });
    wait_until("is on a branch", |shared| {
        settled(shared, checkout)
            && checkout_state(shared, checkout).is_some_and(|state| state.branch == "draft")
    });
    finish();
    wait_until("saved it", |shared| {
        settled(shared, checkout)
            && version_status(shared, checkout)
                .is_some_and(|status| status.error.is_none() && status.changes.is_empty())
    });
    let names = with_shared(|shared| {
        let branches = &version_status(shared, versioned.repository)?.branches;
        Some(branches.iter().map(|branch| branch.name.clone()).collect())
    });
    let mut names: Vec<String> = names.flatten().expect("the repository is shown");
    names.sort();
    assert_eq!(names, ["draft", MAIN_BRANCH]);
}

use super::*;

use be_block_repository::{CheckoutContent, MAIN_BRANCH};
use be_sdk_api::VersionCommand;

/// Another device never read what a branch's files hold. Offline it can't show it: it says so with
/// nothing changed, goes on working, and shows it once the server is back.
#[test]
fn a_branch_not_on_this_device_is_not_shown_offline_and_holds_up_nothing() {
    let harness = Harness::relayed();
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
    flush_and_send();
    kill();

    start(harness.config(harness.directory.join("other device")));
    show_version(checkout, CheckoutContent::CONTENT_TYPE);
    hold(note, be_type_text::TextContent::CONTENT_TYPE);
    on(MAIN_BRANCH, "hello\n");
    let name = "mine".to_owned();
    version(checkout, VersionCommand::CreateBranch { name });
    on("mine", "hello\n");
    flush_and_send();
    // Which files the branch changed is read for its row, what they hold isn't.
    wait_until("lists the draft", |shared| {
        version_status(shared, checkout).is_some_and(|status| {
            let mut rows = status.branches.iter();
            rows.any(|row| row.name == "draft" && row.unsaved == 1)
        })
    });
    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);
    let to_draft = || {
        let branch = "draft".to_owned();
        version(checkout, VersionCommand::Switch { branch });
    };
    to_draft();
    wait_until("could not show it", |shared| {
        settled(shared, checkout)
            && version_status(shared, checkout).is_some_and(|status| status.error.is_some())
    });
    on("mine", "hello\n");
    type_text(note, 0, "Oh ");
    flush();
    wait_until("goes on with its own", |shared| {
        settled(shared, checkout)
            && version_status(shared, checkout).is_some_and(|status| status.changes.len() == 1)
    });

    harness.relay().offline(false);
    wait_until("the server is back", |shared| shared.connected);
    to_draft();
    on("draft", "hello there\n");
}

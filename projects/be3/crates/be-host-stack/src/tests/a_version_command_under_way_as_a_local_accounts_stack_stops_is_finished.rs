use be_block_repository::{CheckoutContent, MAIN_BRANCH};
use be_sdk_api::VersionCommand;
use be_type_text::TextContent;

use super::*;

/// A version command writes several blocks one after the other. A local account's, with no server
/// whose answer could be lost, is finished as its stack stops: the checkout is never left between
/// two branches.
#[test]
fn a_version_command_under_way_as_a_local_accounts_stack_stops_is_finished() {
    let harness = Harness::start();
    let organization = Uuid::now_v7();
    let local = || Config {
        local: true,
        server_url: String::new(),
        organization,
        ..harness.config(harness.directory.join("local"))
    };
    start(local());
    let versioned = start_versioning("hello\n");
    let show = || {
        show_version(versioned.checkout, CheckoutContent::CONTENT_TYPE);
        open(versioned.checkout, CheckoutContent::CONTENT_TYPE);
        open(versioned.note, TextContent::CONTENT_TYPE);
        wait_until("opened both", |shared| {
            settled(shared, versioned.checkout)
                && checkout_state(shared, versioned.checkout).is_some()
                && text_of(shared, versioned.note).is_some()
        });
    };
    show();
    let on = |shared: &Shared, branch: &str| {
        settled(shared, versioned.checkout)
            && checkout_state(shared, versioned.checkout)
                .is_some_and(|state| state.branch == branch)
    };
    version(
        versioned.checkout,
        VersionCommand::CreateBranch {
            name: "draft".into(),
        },
    );
    wait_until("moved onto the new branch", |shared| on(shared, "draft"));
    type_text(versioned.note, 6, "there\n");
    flush();
    version(
        versioned.checkout,
        VersionCommand::Finish {
            description: "There".into(),
        },
    );
    wait_until("saved the change on the branch", |shared| {
        settled(shared, versioned.checkout)
            && version_status(shared, versioned.checkout)
                .is_some_and(|status| status.log.len() == 2 && status.error.is_none())
    });

    let (reached, held) = tokio::sync::oneshot::channel();
    let (go, gone) = tokio::sync::oneshot::channel();
    crate::hold_next_version_write((reached, gone));
    version(
        versioned.checkout,
        VersionCommand::Switch {
            branch: MAIN_BRANCH.to_owned(),
        },
    );
    assert_eq!(
        held.blocking_recv(),
        Ok(versioned.note),
        "the switch reached writing the note"
    );
    stop_now();
    go.send(()).expect("the switch goes on");
    platform::wait_for_stopped();

    start(local());
    show();
    wait_until("switched, the checkout and the note", |shared| {
        on(shared, MAIN_BRANCH) && text_of(shared, versioned.note).as_deref() == Some("hello\n")
    });
}

use super::*;

use be_block_type_host::UNANSWERED;
use be_sdk_api::VersionCommand;

/// An edit the server was sent and never answered is in nothing version control reads while cut
/// off from it: until the server is back no change is saved without it, and no other branch is
/// shown.
#[test]
fn a_change_saved_as_the_connection_drops_lacks_no_edit_made_before_it() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let versioned = start_versioning("hello\n");
    show_version(
        versioned.checkout,
        be_block_repository::CheckoutContent::CONTENT_TYPE,
    );
    hold(versioned.note, be_type_text::TextContent::CONTENT_TYPE);
    wait_until("opened the note", |shared| {
        text_of(shared, versioned.note).is_some()
    });
    version(
        versioned.checkout,
        VersionCommand::CreateBranch {
            name: "draft".into(),
        },
    );
    wait_until("moved onto the new branch", |shared| {
        settled(shared, versioned.checkout)
            && checkout_state(shared, versioned.checkout)
                .is_some_and(|state| state.branch == "draft")
    });
    type_text(versioned.note, 6, "there\n");
    flush_and_send();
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
    let ended = || {
        flush();
        crate::wait_until("ended the command", |shared| {
            version_status(shared, versioned.checkout)
                .filter(|status| !status.busy)
                .map(|status| status.error.clone())
        })
    };
    let finish = || {
        version(
            versioned.checkout,
            VersionCommand::Finish {
                description: "Oh".into(),
            },
        );
        ended()
    };
    let shows = |text: &str| {
        wait_until("showed the edit", |shared| {
            text_of(shared, versioned.note).as_deref() == Some(text)
        });
    };

    send_unanswered(&harness, || type_text(versioned.note, 0, "Oh\n"));
    shows("Oh\nhello\nthere\n");
    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);
    assert_eq!(finish(), Some(UNANSWERED.to_owned()));
    version(
        versioned.checkout,
        VersionCommand::Switch {
            branch: be_block_repository::MAIN_BRANCH.to_owned(),
        },
    );
    assert_eq!(ended(), Some(UNANSWERED.to_owned()));
    shows("Oh\nhello\nthere\n");

    harness.relay().offline(false);
    retry_now();
    wait_until("reached the server again", |shared| shared.connected);
    flush_and_send();
    assert_eq!(finish(), None);
    shows("Oh\nhello\nthere\n");
    wait_until("listed nothing the change lacks", |shared| {
        version_status(shared, versioned.checkout).is_some_and(|status| status.changes.is_empty())
    });
}

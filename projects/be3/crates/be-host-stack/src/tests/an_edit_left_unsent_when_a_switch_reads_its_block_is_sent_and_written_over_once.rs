use super::*;

use be_sdk_api::VersionCommand;

/// A version command that read this device's edit of a block before it was sent waits for it
/// to be sent and writes over it: the edit stays on the branch it was made on, once, and is not
/// merged into the one shown.
#[test]
fn an_edit_left_unsent_when_a_switch_reads_its_block_is_sent_and_written_over_once() {
    let harness = Harness::start();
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

    // This device types a line at the top of the note and seals it, but the outbox holds it.
    crate::hold_drains(true);
    type_text(versioned.note, 0, "Oh\n");
    flush();
    let unsent = crate::wait_until("sealed the typed line into the outbox", |shared| {
        let peer = shared.peer.as_ref()?;
        peer.pending_commits(versioned.note).last().copied()
    });

    let (reached, held) = tokio::sync::oneshot::channel();
    let (go, gone) = tokio::sync::oneshot::channel();
    crate::hold_next_version_write((reached, gone));
    version(
        versioned.checkout,
        VersionCommand::Switch {
            branch: be_block_repository::MAIN_BRANCH.to_owned(),
        },
    );
    assert_eq!(
        held.blocking_recv(),
        Ok(versioned.note),
        "the switch reached writing the note"
    );
    crate::hold_drains(false);
    go.send(()).expect("the switch waits");

    wait_until("finished the switch", |shared| {
        settled(shared, versioned.checkout)
            && version_status(shared, versioned.checkout)
                .is_some_and(|status| status.error.is_none())
    });
    let (text, after) = runtime().block_on(async {
        let peer = harness.outside_peer().await;
        let head = peer
            .remote_head(versioned.note)
            .await
            .expect("the note's head is read")
            .expect("the note has a head");
        let text = peer
            .open::<be_type_text::TextContent>(versioned.note)
            .await
            .expect("the note opens")
            .map(|content| be_type_text::TextBlock::text(&content));
        let after = peer
            .descends(head, unsent)
            .await
            .expect("the history is read");
        (text, after)
    });
    assert_eq!(text.as_deref(), Some("hello\n"));
    assert!(
        after,
        "what the switch wrote follows the edit it waited for"
    );

    version(
        versioned.checkout,
        VersionCommand::Switch {
            branch: "draft".into(),
        },
    );
    wait_until("shows the typed line on its branch", |shared| {
        settled(shared, versioned.checkout)
            && text_of(shared, versioned.note).as_deref() == Some("Oh\nhello\nthere\n")
    });
}

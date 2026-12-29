use be_block_repository::CheckoutContent;
use be_sdk_api::VersionCommand;
use be_type_text::{TextBlock, TextContent};

use super::*;

/// A version waits until the server ordered the edits it is to hold (`after_order`). The stack
/// stops while the server is silent: no version is made without the edit, a notice says so, and
/// the edit is kept.
#[test]
fn a_version_waiting_for_the_servers_order_as_the_stack_stops_is_told_not_made() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let versioned = start_versioning("hello\n");
    show_version(versioned.checkout, CheckoutContent::CONTENT_TYPE);
    open(versioned.note, TextContent::CONTENT_TYPE);
    wait_until("joined the note's session", |shared| {
        shared.joined.contains(&versioned.note) && settled(shared, versioned.checkout)
    });
    flush_and_send();

    harness.relay().stall();
    let edit = TextBlock::insert(&TextBlock::of("hello\n"), TYPIST, 5, b" there")
        .expect("there is somewhere to type");
    operate(versioned.note, TextContent::encode_operation(&edit));
    version(
        versioned.checkout,
        VersionCommand::Finish {
            description: "There".into(),
        },
    );
    wait_until("the version waits", |shared| shared.held_for_server == 1);
    stop_now();
    platform::wait_for_stopped();
    let shown = be_host_base::notices::shown();
    assert!(shown.iter().any(|notice| notice.message
        == "The version change was not made: the server did not answer in time."));
    be_host_base::notices::clear();

    harness.connect();
    show_version(versioned.checkout, CheckoutContent::CONTENT_TYPE);
    wait_until(
        "lists the edit as changed since the only version",
        |shared| {
            settled(shared, versioned.checkout)
                && version_status(shared, versioned.checkout)
                    .is_some_and(|status| status.log.len() == 1 && status.changes.len() == 1)
        },
    );
    open(versioned.note, TextContent::CONTENT_TYPE);
    wait_until("opened the note as typed", |shared| {
        text_of(shared, versioned.note).as_deref() == Some("hello there\n")
    });
}

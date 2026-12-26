use super::*;

use be_sdk_api::VersionCommand;
use be_type_text::{TextBlock, TextContent};

/// A change of a block waits while the block closes, which waits for the server's order
/// (`Wanted::after_closing`). A version asked after it holds it: it goes behind it, however soon
/// the order is there.
#[test]
fn a_version_holds_the_change_of_a_closing_block_asked_before_it() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let versioned = start_versioning("hello\n");
    show_version(
        versioned.checkout,
        be_block_repository::CheckoutContent::CONTENT_TYPE,
    );
    open(versioned.note, TextContent::CONTENT_TYPE);
    wait_until("joined the note's session", |shared| {
        shared.joined.contains(&versioned.note) && settled(shared, versioned.checkout)
    });

    harness.relay().hold_requests(true);
    let edit = TextBlock::insert(&TextBlock::of("hello\n"), TYPIST, 5, b" there")
        .expect("there is somewhere to type");
    operate(versioned.note, TextContent::encode_operation(&edit));
    close(versioned.note);
    let file = b"from a file\n".to_vec();
    assert!(crate::from_file(
        versioned.note,
        TextContent::CONTENT_TYPE,
        "note.md".into(),
        file
    ));
    version(
        versioned.checkout,
        VersionCommand::Finish {
            description: "From a file".into(),
        },
    );
    wait_until("held both", |shared| shared.held_for_server == 2);

    harness.relay().hold_requests(false);
    wait_until("finished the version", |shared| {
        settled(shared, versioned.checkout)
            && version_status(shared, versioned.checkout)
                .is_some_and(|status| status.error.is_none() && status.log.len() == 2)
    });
    open(versioned.note, TextContent::CONTENT_TYPE);
    wait_until("opened the note from the file", |shared| {
        text_of(shared, versioned.note).as_deref() == Some("from a file\n")
    });
    flush_and_send();
    wait_until("read the status again", |shared| {
        settled(shared, versioned.checkout)
    });
    let changes = with_shared(|shared| {
        version_status(shared, versioned.checkout).map(|status| status.changes.len())
    });
    assert_eq!(changes, Some(Some(0)), "the version lacks the file");
}

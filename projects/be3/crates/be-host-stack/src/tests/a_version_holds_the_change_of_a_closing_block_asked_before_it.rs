use super::*;

use be_block_content::ChildChange;
use be_sdk_api::VersionCommand;
use be_type_workspace::FolderContent;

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
    open(versioned.folder, FolderContent::CONTENT_TYPE);
    wait_until("joined the folder's session", |shared| {
        shared.joined.contains(&versioned.folder) && settled(shared, versioned.checkout)
    });

    harness.relay().hold_requests(true);
    let listed = be_type_workspace::Folder::default().add(Uuid::new_v4());
    operate(versioned.folder, FolderContent::encode_operation(&listed));
    close(versioned.folder);
    let last = change_child(
        versioned.folder,
        FolderContent::CONTENT_TYPE,
        ChildChange::Add(Uuid::new_v4()),
    )
    .expect("the folder's type is known");
    version(
        versioned.checkout,
        VersionCommand::Finish {
            description: "Listed two".into(),
        },
    );
    wait_until("held both", |shared| shared.held_for_server == 2);
    assert_eq!(last.answer(), None, "the folder has yet to close");

    harness.relay().hold_requests(false);
    assert!(made(Some(last)));
    wait_until("finished the version", |shared| {
        settled(shared, versioned.checkout)
            && version_status(shared, versioned.checkout)
                .is_some_and(|status| status.error.is_none() && status.log.len() == 2)
    });
    flush_and_send();
    wait_until("read the status again", |shared| {
        settled(shared, versioned.checkout)
    });
    let changes = with_shared(|shared| {
        version_status(shared, versioned.checkout).map(|status| status.changes.len())
    });
    assert_eq!(changes, Some(Some(0)), "the version lacks the last change");
}

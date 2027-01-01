use super::*;

use be_block_repository::{CheckoutContent, MAIN_BRANCH};
use be_sdk_api::VersionCommand;

/// A checkout is deleted with no question asked, whatever is unsaved on its branches: restored, it
/// has all of it, on the branches not shown too.
#[test]
fn a_checkout_restored_from_the_deleted_blocks_has_every_branchs_change() {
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
    type_text(note, 5, " draft");
    flush_and_send();
    let name = "draft".to_owned();
    version(checkout, VersionCommand::CreateBranch { name });
    lists("took the change along", &[("draft", 1), (MAIN_BRANCH, 0)]);
    let branch = MAIN_BRANCH.to_owned();
    version(checkout, VersionCommand::Switch { branch });
    wait_until("moved to main", |shared| {
        settled(shared, checkout) && text_of(shared, note).as_deref() == Some("hello\n")
    });
    type_text(note, 5, " main");
    flush_and_send();

    let place = node(checkout).and_then(|node| node.parent);
    set_parent(checkout, be_block_graph::BlockParent::Detached);
    wait_until("deleted the checkout", |shared| {
        shared.graph.deletions().root(note) == Some(checkout)
    });
    set_parent(checkout, place.expect("the checkout had a place"));
    wait_until("restored the checkout", |shared| {
        shared.graph.deletions().root(note).is_none()
    });

    lists("has both changes", &[("draft", 1), (MAIN_BRANCH, 1)]);
    let reads = |told: &str, text: &str| {
        wait_until(told, |shared| {
            settled(shared, checkout) && text_of(shared, note).as_deref() == Some(text)
        });
    };
    reads("main reads as it was left", "hello main\n");
    let branch = "draft".to_owned();
    version(checkout, VersionCommand::Switch { branch });
    reads("the draft reads as it was left", "hello draft\n");
}

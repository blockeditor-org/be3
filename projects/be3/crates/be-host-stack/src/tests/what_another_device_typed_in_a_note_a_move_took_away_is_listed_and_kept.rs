use super::*;

use be_block_repository::{CheckoutContent, MAIN_BRANCH};
use be_sdk_api::VersionCommand;

/// A note only the draft has is taken away as the checkout shows main, and another device that
/// had yet to hear of it typed in it: it is listed on main, as a change of that one, and the draft
/// has it as it was left.
#[test]
fn what_another_device_typed_in_a_note_a_move_took_away_is_listed_and_kept() {
    let harness = Harness::start();
    harness.connect();
    let versioned = start_versioning("hello\n");
    let (checkout, folder) = (versioned.checkout, versioned.folder);
    show_version(checkout, CheckoutContent::CONTENT_TYPE);
    hold(folder, be_type_workspace::FolderContent::CONTENT_TYPE);
    let on = |branch: &str| {
        wait_until(&format!("shows {branch}"), |shared| {
            settled(shared, checkout)
                && checkout_state(shared, checkout).is_some_and(|state| state.branch == branch)
        });
    };
    let to = |branch: &str| {
        let name = branch.to_owned();
        version(checkout, VersionCommand::Switch { branch: name });
        on(branch);
    };
    let name = "draft".to_owned();
    version(checkout, VersionCommand::CreateBranch { name });
    on("draft");
    let added = Uuid::new_v4();
    create(
        added,
        be_type_text::TextContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Block(folder),
        be_block_content::BlockMetadata::named("Added"),
        Some(be_type_text::TextBlock::of("one\n").written()),
        false,
    );
    assert!(made(change_child(
        folder,
        be_type_workspace::FolderContent::CONTENT_TYPE,
        be_block_content::ChildChange::Add(added)
    )));
    flush_and_send();
    let lists = |shared: &Shared| {
        let held = shared.blocks.get(&folder)?;
        let held = be_type_workspace::FolderContent::decode(held.bytes()).ok()?;
        Some(held.root().blocks().contains(&added))
    };
    to(MAIN_BRANCH);
    wait_until("the note is gone", |shared| lists(shared) == Some(false));

    runtime().block_on(async {
        let peer = harness.outside_peer().await;
        let head = peer.remote_head(added).await.expect("the head is read");
        let text = be_type_text::TextBlock::of("one two\n");
        let saved = peer.save(added, &text, head).await.expect("it is saved");
        saved.published().expect("nothing else moved it");
    });
    let reads = |text: &'static str| {
        wait_until(&format!("the note reads {text}"), |shared| {
            lists(shared) == Some(true)
                && settled(shared, checkout)
                && text_of(shared, added).as_deref() == Some(text)
        });
    };
    wait_until("lists the note", |shared| lists(shared) == Some(true));
    hold(added, be_type_text::TextContent::CONTENT_TYPE);
    reads("one two\n");
    to("draft");
    reads("one\n");
    to(MAIN_BRANCH);
    reads("one two\n");
}

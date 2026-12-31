use super::*;

use be_block_repository::{CheckoutContent, MAIN_BRANCH};
use be_sdk_api::VersionCommand;
use be_type_workspace::FolderContent;

/// This account sees a checkout, but not what the folder it is in lies in. Where a block's parents
/// go beyond what it sees, the block isn't taken for one a move took out.
#[test]
fn a_note_in_a_folder_of_a_shared_checkout_stays_there_as_it_is_edited() {
    let harness = Harness::start();
    let place = be_block_graph::BlockParent::Block(folder_in_one_not_seen(&harness));
    let versioned = start_versioning_in(place, "hello\n");
    let (checkout, folder) = (versioned.checkout, versioned.folder);
    show_version(checkout, CheckoutContent::CONTENT_TYPE);
    let (inner, note) = (Uuid::new_v4(), Uuid::new_v4());
    let within = be_block_graph::BlockParent::Block;
    let put = |block, to, name, of, content| {
        let name = be_block_content::BlockMetadata::named(name);
        create(block, of, within(to), name, Some(content), false);
        let listing = be_block_content::ChildChange::Add(block);
        assert!(made(change_child(to, FolderContent::CONTENT_TYPE, listing)));
    };
    let content = FolderContent::default().written();
    put(inner, folder, "Inner", FolderContent::CONTENT_TYPE, content);
    let content = be_type_text::TextBlock::of("one\n").written();
    let text = be_type_text::TextContent::CONTENT_TYPE;
    put(note, inner, "Inner note", text, content);
    flush_and_send();
    let on = |branch: &str, changed: usize| {
        wait_until(&format!("shows {branch}"), |shared| {
            settled(shared, checkout)
                && checkout_state(shared, checkout).is_some_and(|state| state.branch == branch)
                && version_status(shared, checkout)
                    .is_some_and(|status| status.changes.len() == changed)
        });
        let error = with_shared(|shared| version_status(shared, checkout)?.error.clone());
        assert_eq!(error.flatten(), None);
        let parents = [inner, note].map(|block| node(block).and_then(|node| node.parent));
        assert_eq!(parents, [Some(within(folder)), Some(within(inner))]);
    };
    on(MAIN_BRANCH, 3);
    let description = "Another note".to_owned();
    version(checkout, VersionCommand::Finish { description });
    on(MAIN_BRANCH, 0);
    hold(note, text);
    hold(folder, FolderContent::CONTENT_TYPE);
    type_text(note, 3, " two");
    flush_and_send();
    on(MAIN_BRANCH, 1);
    let name = "draft".to_owned();
    version(checkout, VersionCommand::CreateBranch { name });
    on("draft", 1);
    let branch = MAIN_BRANCH.to_owned();
    version(checkout, VersionCommand::Switch { branch });
    on(MAIN_BRANCH, 0);
    let listed = with_shared(|shared| {
        let held = shared.blocks.get(&folder)?;
        let held = FolderContent::decode(held.bytes()).ok()?;
        Some(held.root().blocks())
    });
    let listed = listed.flatten().expect("the folder is open");
    assert_eq!(listed.len(), 2, "nothing is listed beside the folder");
}

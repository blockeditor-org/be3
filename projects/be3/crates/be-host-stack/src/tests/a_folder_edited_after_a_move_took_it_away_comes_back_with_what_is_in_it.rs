use super::*;

use be_block_repository::{CheckoutContent, MAIN_BRANCH};
use be_sdk_api::VersionCommand;
use be_type_workspace::FolderContent;

/// Another device that had yet to hear of a move adds a note to a folder the move took away: the
/// folder is listed again, with the note it had still in it.
#[test]
fn a_folder_edited_after_a_move_took_it_away_comes_back_with_what_is_in_it() {
    let harness = Harness::start();
    harness.connect();
    let versioned = start_versioning("hello\n");
    let (checkout, folder) = (versioned.checkout, versioned.folder);
    show_version(checkout, CheckoutContent::CONTENT_TYPE);
    hold(folder, FolderContent::CONTENT_TYPE);
    let on = |branch: &str| {
        wait_until(&format!("shows {branch}"), |shared| {
            settled(shared, checkout)
                && checkout_state(shared, checkout).is_some_and(|state| state.branch == branch)
        });
    };
    let lists = |shared: &Shared, folder: Uuid| -> Vec<Uuid> {
        let held = shared.blocks.get(&folder);
        let held = held.and_then(|held| FolderContent::decode(held.bytes()).ok());
        held.map_or_else(Vec::new, |held| held.root().blocks())
    };
    let add = |to: Uuid, block: Uuid| {
        let listing = be_block_content::ChildChange::Add(block);
        assert!(made(change_child(to, FolderContent::CONTENT_TYPE, listing)));
    };
    let put = |to: Uuid, of: Uuid, name: &str| {
        let block = Uuid::new_v4();
        let content = match of == FolderContent::CONTENT_TYPE {
            true => FolderContent::default().written(),
            false => be_type_text::TextBlock::of("inner\n").written(),
        };
        let at = be_block_graph::BlockParent::Block(to);
        let name = be_block_content::BlockMetadata::named(name);
        create(block, of, at, name, Some(content), false);
        add(to, block);
        block
    };
    let name = "draft".to_owned();
    version(checkout, VersionCommand::CreateBranch { name });
    on("draft");
    let inner = put(folder, FolderContent::CONTENT_TYPE, "Inner");
    let note = put(inner, be_type_text::TextContent::CONTENT_TYPE, "Note");
    hold(inner, FolderContent::CONTENT_TYPE);
    flush_and_send();
    wait_until("has both", |shared| {
        lists(shared, folder).contains(&inner) && lists(shared, inner) == [note]
    });

    let branch = MAIN_BRANCH.to_owned();
    version(checkout, VersionCommand::Switch { branch });
    on(MAIN_BRANCH);
    wait_until("the folder is gone", |shared| {
        !lists(shared, folder).contains(&inner)
    });
    let at = be_block_graph::BlockParent::Block(inner);
    runtime().block_on(async {
        let peer = harness.outside_peer().await;
        let head = peer.remote_head(inner).await.expect("the head is read");
        let content = peer.open::<FolderContent>(inner).await;
        let mut content = content.expect("it opens").expect("it has content");
        content.apply(&content.root().add(versioned.note));
        let saved = peer.save(inner, &content, head).await;
        let saved = saved.expect("it is saved");
        saved.published().expect("nothing else moved it");
    });
    wait_until("lists the folder with what is in it", |shared| {
        let parent = |block| shared.graph.get(block).and_then(|node| node.parent);
        lists(shared, folder).contains(&inner)
            && lists(shared, inner) == [note, versioned.note]
            && parent(inner) == Some(be_block_graph::BlockParent::Block(folder))
            && parent(note) == Some(at)
    });
}

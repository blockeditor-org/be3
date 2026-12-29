use super::*;
use be_block_graph::BlockParent;
use be_type_text::{TextBlock, TextContent};
use be_type_workspace::{FolderContent, WorkspaceContent};

use crate::search::held_blocks;

/// A folder moves to another workspace from a device whose mirror holds nothing in it: the note
/// two folders down is indexed where it is now, and no longer where it was.
#[test]
fn a_folder_moved_to_another_workspace_is_searched_there_with_what_was_never_listed() {
    let harness = Harness::start();
    harness.connect();
    let workspace = |name| {
        let content_type = WorkspaceContent::CONTENT_TYPE;
        let team = made(content_type, BlockParent::Root, name, None);
        let index = crate::wait_until("named and caught up its index", |shared| {
            let index = index_named(shared, team)?;
            let settled = shared.search.settled_at.contains_key(&index);
            settled.then_some(index)
        });
        (team, index)
    };
    let ((team, team_index), (crew, crew_index)) = (workspace("Team"), workspace("Crew"));
    let folder = FolderContent::CONTENT_TYPE;
    let outer = made(folder, BlockParent::Block(crew), "Outer", None);
    let inner = made(folder, BlockParent::Block(outer), "Inner", None);
    let parent = BlockParent::Block(inner);
    let note = made(TextContent::CONTENT_TYPE, parent, "Note", Some("quinces"));
    flush_and_send();
    wait_until("indexed the note", |shared| shared.search.indexed());
    let peer = with_shared(|shared| shared.peer.clone())
        .flatten()
        .expect("the stack has a peer");
    let holds = |index| {
        !runtime()
            .block_on(held_blocks(&peer, index, &[note]))
            .is_empty()
    };
    assert!(holds(crew_index) && !holds(team_index));

    with_shared_mut(|shared| {
        shared.graph.forget(note);
        shared.graph.forget(inner);
    });
    set_parent(outer, BlockParent::Block(team));
    flush_and_send();
    wait_until("indexed the note where it is now", |shared| {
        shared.search.indexed() && holds(team_index) && !holds(crew_index)
    });
}

fn made(content_type: Uuid, parent: BlockParent, name: &str, text: Option<&str>) -> Uuid {
    let block = Uuid::new_v4();
    let content = text.map(|text| TextBlock::of(text).written());
    let metadata = be_block_content::BlockMetadata::named(name);
    create(block, content_type, parent, metadata, content, false);
    block
}

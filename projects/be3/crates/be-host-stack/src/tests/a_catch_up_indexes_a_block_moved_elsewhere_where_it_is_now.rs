use super::*;
use be_block_graph::BlockParent;
use be_type_text::{TextBlock, TextContent};
use be_type_workspace::WorkspaceContent;

use crate::search::held_blocks;

/// A catch-up may hear of a move before the mirror does: the block was indexed again where the
/// mirror still held it, for everyone in the workspace it left, and not in the one it came to.
#[test]
fn a_catch_up_indexes_a_block_moved_elsewhere_where_it_is_now() {
    let harness = Harness::start();
    harness.connect();
    let workspace = |name| {
        let team = made(
            WorkspaceContent::CONTENT_TYPE,
            BlockParent::Root,
            name,
            None,
        );
        let index = crate::wait_until("named and caught up its index", |shared| {
            let index = index_named(shared, team)?;
            shared
                .search
                .settled_at
                .contains_key(&index)
                .then_some(index)
        });
        (team, index)
    };
    let ((team, team_index), (crew, crew_index)) = (workspace("Team"), workspace("Crew"));
    let from = BlockParent::Block(crew);
    let note = made(TextContent::CONTENT_TYPE, from, "Note", Some("quinces"));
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
    assert!(holds(crew_index));

    let other = Device::online(&harness);
    let device = other.peer.borrow().clone();
    let moved = device.set_parent(note, BlockParent::Block(team));
    other.runtime.block_on(moved).expect("it is moved");
    wait_until("heard of the move", |shared| {
        let node = shared.graph.get(note);
        node.is_some_and(|node| node.parent == Some(BlockParent::Block(team)))
    });
    let settled = with_shared_mut(|shared| {
        shared.graph.unmove(note, from);
        shared.search.caught_up.clear();
        shared.search.settled_at.clone()
    })
    .expect("the stack runs");
    retry_now();
    wait_until("caught both up again", |shared| {
        let past = |index| shared.search.settled_at.get(&index) > settled.get(&index);
        past(team_index) && past(crew_index) && shared.search.indexed()
    });

    assert!(holds(team_index));
    assert!(!holds(crew_index));
}

fn made(content_type: Uuid, parent: BlockParent, name: &str, text: Option<&str>) -> Uuid {
    let block = Uuid::new_v4();
    let content = text.map(|text| TextBlock::of(text).written());
    let metadata = be_block_content::BlockMetadata::named(name);
    create(block, content_type, parent, metadata, content, false);
    block
}

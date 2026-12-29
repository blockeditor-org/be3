use be_block_graph::{Access, BlockParent};
use be_type_workspace::{FolderContent, WorkspaceContent};

use super::*;

/// A folder moved out of a workspace shared with this account, which may only view that since: the
/// move is set aside. Discarded, the folder is listed no more in the workspace it was to go to.
#[test]
fn a_block_whose_move_is_set_aside_and_discarded_is_listed_where_it_was() {
    let harness = Harness::relayed();
    let shared = SharedWorkspace::new(&harness, false);
    let make = |content_type, parent, name| {
        let block = Uuid::new_v4();
        let metadata = be_block_content::BlockMetadata::named(name);
        create(block, content_type, parent, metadata, None, false);
        block
    };
    let theirs = BlockParent::Block(shared.block);
    let orchard = make(FolderContent::CONTENT_TYPE, theirs, "Orchard");
    let mine = make(WorkspaceContent::CONTENT_TYPE, BlockParent::Root, "Mine");
    ask_for(vec![
        Query::Block(shared.block),
        Query::Block(orchard),
        Query::Block(mine),
    ]);
    flush_and_send();

    harness.relay().offline(true);
    wait_until("noticed the server was gone", |held| !held.connected);
    let workspace = WorkspaceContent::CONTENT_TYPE;
    let listed = be_block_content::ChildChange::Add(orchard);
    assert!(made(change_child(mine, workspace, listed)));
    set_parent(orchard, BlockParent::Block(mine));
    flush();
    shared.grant(Access::View);
    harness.relay().offline(false);
    retry_now();
    let lists = move |held: &Shared| held.graph.get(mine)?.refers_to(orchard);
    wait_until("set the move aside", |held| {
        held.connected
            && held.waiting == 0
            && held.unsent.iter().any(|unsent| unsent.block == orchard)
            && lists(held) == Some(true)
    });
    discard_listed(orchard);
    wait_until("listed it no more", |held| {
        lists(held) == Some(false)
            && held.graph.get(orchard).and_then(|node| node.parent) == Some(theirs)
    });
}

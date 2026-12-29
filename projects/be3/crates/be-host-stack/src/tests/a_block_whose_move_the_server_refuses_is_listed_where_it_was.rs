use be_block_content::ChildChange;
use be_block_graph::BlockParent;
use be_type_workspace::{FolderContent, WorkspaceContent};

use super::*;

/// A move changes what both folders list before the server is asked for the block's new place. As
/// it refuses that, the block is listed in its old folder again and no more in the new one, and the
/// person is told why.
#[test]
fn a_block_whose_move_the_server_refuses_is_listed_where_it_was() {
    let harness = Harness::relayed();
    harness.connect();
    let made_in = |content_type, parent, name| {
        let block = Uuid::new_v4();
        let metadata = be_block_content::BlockMetadata::named(name);
        create(block, content_type, parent, metadata, None, false);
        block
    };
    let folder = FolderContent::CONTENT_TYPE;
    let team = made_in(WorkspaceContent::CONTENT_TYPE, BlockParent::Root, "Team");
    let within = |parent, name| made_in(folder, BlockParent::Block(parent), name);
    let (attic, cellar) = (within(team, "Attic"), within(team, "Cellar"));
    let orchard = within(attic, "Orchard");
    wait_until("knew folders", |_| is_known(folder));
    assert!(made(change_child(attic, folder, ChildChange::Add(orchard))));
    ask_for(vec![
        Query::Block(attic),
        Query::Block(cellar),
        Query::Block(orchard),
    ]);
    flush_and_send();

    // Refused, as another device put the one under the other meanwhile.
    let other = Device::past_the_relay(&harness);
    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);
    let peer = other.peer.borrow().clone();
    other
        .runtime
        .block_on(peer.set_parent(cellar, BlockParent::Block(orchard)))
        .expect("the other device moves it");
    assert!(made(change_child(
        cellar,
        folder,
        ChildChange::Add(orchard)
    )));
    set_parent(orchard, BlockParent::Block(cellar));
    assert!(made(change_child(
        attic,
        folder,
        ChildChange::Delete(orchard)
    )));
    let listed = |shared: &Shared, folder| shared.graph.get(folder)?.refers_to(orchard);
    wait_until("moved it here", |shared| {
        listed(shared, attic) == Some(false) && listed(shared, cellar) == Some(true)
    });
    flush();
    harness.relay().offline(false);
    retry_now();

    wait_until("listed it where it was", |shared| {
        listed(shared, attic) == Some(true)
            && listed(shared, cellar) == Some(false)
            && shared.graph.get(orchard).and_then(|node| node.parent)
                == Some(BlockParent::Block(attic))
    });
    assert_eq!(
        noticed("“Orchard”"),
        "The server refused to move “Orchard”: it would lie in itself."
    );
}

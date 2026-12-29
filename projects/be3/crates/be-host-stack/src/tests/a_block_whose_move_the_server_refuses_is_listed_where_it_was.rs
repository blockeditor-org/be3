use be_block_graph::BlockParent;

use super::*;

/// A move changes what both folders list before the server is asked for the block's new place. As
/// it refuses that, the block is listed in its old folder again and no more in the new one, and the
/// person is told why.
#[test]
fn a_block_whose_move_the_server_refuses_is_listed_where_it_was() {
    let harness = Harness::relayed();
    harness.connect();
    let [attic, cellar, _, orchard] = four_folders();

    // Refused, as another device put the one under the other meanwhile.
    let other = Device::past_the_relay(&harness);
    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);
    let peer = other.peer.borrow().clone();
    other
        .runtime
        .block_on(peer.set_parent(cellar, BlockParent::Block(orchard)))
        .expect("the other device moves it");
    move_between(orchard, attic, cellar);
    flush();
    harness.relay().offline(false);
    retry_now();

    wait_until("listed it where it was", |shared| {
        let lists = |folder| shared.graph.get(folder)?.refers_to(orchard);
        [attic, cellar].map(lists) == [Some(true), Some(false)]
            && shared.graph.get(orchard).and_then(|node| node.parent)
                == Some(BlockParent::Block(attic))
    });
    assert_eq!(
        noticed("“Orchard”"),
        "The server refused to move “Orchard”: it would lie in itself."
    );
}

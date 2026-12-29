use be_block_graph::BlockParent;

use super::*;

/// The folders took a move of a block that is itself damaged on this device. Discarded, the block is
/// listed again in the folder the server has it in, and no more in the other.
#[test]
fn a_block_whose_damaged_move_is_discarded_is_listed_where_it_was() {
    let harness = Harness::relayed();
    let personal = harness.connect_personal();
    let [attic, cellar, _, orchard] = four_folders();
    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);
    move_between(orchard, attic, cellar);
    flush();
    stop();
    damage_waiting(&harness.directory.join("personal"), orchard, false);

    harness.relay().offline(false);
    harness.start_in(personal);
    ask_for(vec![
        Query::Block(attic),
        Query::Block(cellar),
        Query::Block(orchard),
    ]);
    let lists = |shared: &Shared| {
        let lists = |folder| shared.graph.get(folder)?.refers_to(orchard);
        [attic, cellar].map(lists)
    };
    wait_until("listed the move as damaged", |shared| {
        shared.unsent.iter().any(|unsent| unsent.block == orchard)
            && shared.connected
            && lists(shared) == [Some(false), Some(true)]
    });
    discard_listed(orchard);
    wait_until("listed it where it is", |shared| {
        lists(shared) == [Some(true), Some(false)]
            && shared.graph.get(orchard).and_then(|node| node.parent)
                == Some(BlockParent::Block(attic))
    });
}

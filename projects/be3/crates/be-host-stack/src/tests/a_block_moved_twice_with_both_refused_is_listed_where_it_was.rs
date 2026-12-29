use be_block_graph::BlockParent;

use super::*;

/// A block moved twice offline, both of which the server refuses, is listed in the folder it was in
/// first and in neither of the others.
#[test]
fn a_block_moved_twice_with_both_refused_is_listed_where_it_was() {
    let harness = Harness::relayed();
    harness.connect();
    let [attic, cellar, loft, orchard] = four_folders();

    // Refused, as another device put both under it meanwhile.
    let other = Device::past_the_relay(&harness);
    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);
    let peer = other.peer.borrow().clone();
    for under in [cellar, loft] {
        other
            .runtime
            .block_on(peer.set_parent(under, BlockParent::Block(orchard)))
            .expect("the other device moves it");
    }
    for (from, to) in [(attic, cellar), (cellar, loft)] {
        move_between(orchard, from, to);
    }
    flush();
    harness.relay().offline(false);
    retry_now();

    wait_until("listed it where it was", |shared| {
        let lists = |folder| shared.graph.get(folder)?.refers_to(orchard);
        [attic, cellar, loft].map(lists) == [Some(true), Some(false), Some(false)]
            && shared.graph.get(orchard).and_then(|node| node.parent)
                == Some(BlockParent::Block(attic))
    });
    assert_eq!(
        notices_about("“Orchard”").len(),
        1,
        "one refusal, said twice"
    );
}

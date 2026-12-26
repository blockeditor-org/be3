use super::*;

/// Every open block, and each one search knows no place of, asks for listings of its own, so
/// one that looked at every block held would make many blocks cost that times how many.
#[test]
fn a_blocks_listing_looks_at_what_it_holds_however_many_are_held() {
    let folder = Uuid::from_u128(1);
    let child = |id: u128| Node {
        parent: Some(BlockParent::Block(folder)),
        ..node(Uuid::from_u128(id))
    };
    let looked_at = |others: u128| {
        let mut graph = Graph::default();
        let one = Uuid::from_u128(2);
        let mut nodes = vec![node(folder)];
        nodes.extend((100..100 + others).map(|id| node(Uuid::from_u128(id))));
        listed(&mut graph, nodes, 1);
        let children = Listing::Children(BlockParent::Block(folder));
        graph.want(Owner::Host, vec![Query::Roots, Query::Children(folder)]);
        graph.listed([(children, vec![child(2), child(3)], 2)]);
        let looked_at = [children, Listing::Block(one), Listing::References(one)]
            .map(|listing| graph.nodes.listable(listing).count());
        // Nothing left its last listing: nothing is looked at again for whether it is kept.
        assert_eq!(graph.listings.take_to_check().len(), 0);
        graph.want(Owner::Host, vec![Query::Roots]);
        assert!(
            !graph.nodes.contains_key(&one),
            "a listing's blocks leave with it"
        );
        assert_eq!(graph.nodes.len() as u128, others + 1);
        looked_at
    };
    assert_eq!(looked_at(1), [2, 1, 0]);
    assert_eq!(looked_at(1000), looked_at(1));
}

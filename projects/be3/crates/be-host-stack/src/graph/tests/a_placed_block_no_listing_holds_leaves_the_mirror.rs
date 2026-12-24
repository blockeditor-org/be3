use super::*;

#[test]
fn a_placed_block_no_listing_holds_leaves_the_mirror() {
    let (folder, child) = (Uuid::from_u128(1), Uuid::from_u128(2));
    let mut graph = Graph::default();
    listed(&mut graph, vec![node(folder)], 1);
    graph.placing(child, true);
    graph.put(
        Node {
            parent: Some(BlockParent::Block(folder)),
            ..node(child)
        },
        1,
    );
    assert!(
        graph.get(child).is_some(),
        "held while its parent has yet to report it"
    );

    graph.refer(folder, vec![child]);
    graph.want(Owner::Open, vec![Query::Block(Uuid::from_u128(3))]);

    assert!(graph.get(child).is_none(), "nothing lists it");
}

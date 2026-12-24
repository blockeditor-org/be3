use super::*;

#[test]
fn a_block_under_a_deleted_one_is_deleted_with_it() {
    let folder = Uuid::from_u128(1);
    let inside = Uuid::from_u128(2);
    let kept = Uuid::from_u128(3);
    let shared = Uuid::from_u128(4);
    let mut graph = Graph::default();
    listed(
        &mut graph,
        vec![
            Node {
                parent: Some(BlockParent::Detached),
                references: Some(vec![inside]),
                ..node(folder)
            },
            Node {
                parent: Some(BlockParent::Block(folder)),
                ..node(inside)
            },
            node(kept),
            Node {
                parent: Some(BlockParent::Block(Uuid::from_u128(99))),
                ..node(shared)
            },
            Node {
                parent: Some(BlockParent::Block(Uuid::from_u128(99))),
                held: false,
                ..node(Uuid::from_u128(5))
            },
        ],
        1,
    );

    assert_eq!(graph.deletions().root(folder), Some(folder));
    assert_eq!(graph.deletions().root(inside), Some(folder));
    assert_eq!(graph.deletions().root(kept), None);
    assert_eq!(
        graph.deletions().root(shared),
        None,
        "a block whose parent it cannot see is not taken for deleted"
    );
    assert_eq!(
        graph.deletions().root(Uuid::from_u128(5)),
        Some(Uuid::from_u128(5)),
        "unless the server says that parent no longer lists it"
    );

    graph.placing(folder, true);
    assert_eq!(
        graph.deletions().root(inside),
        None,
        "a block the host is placing is not taken for deleted while it waits"
    );
    graph.placing(folder, false);
    assert_eq!(graph.deletions().root(inside), Some(folder));

    graph.update(folder, |node| node.parent = Some(BlockParent::Root));
    assert_eq!(
        graph.deletions().root(inside),
        None,
        "restoring the folder restores what is inside"
    );

    graph.update(folder, |node| node.references = Some(Vec::new()));
    assert_eq!(
        graph.deletions().root(inside),
        Some(inside),
        "a block its parent no longer lists is deleted, though its parent is the same"
    );
}

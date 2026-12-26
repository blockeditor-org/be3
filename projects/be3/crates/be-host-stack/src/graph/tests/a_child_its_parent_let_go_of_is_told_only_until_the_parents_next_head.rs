use super::*;

#[test]
fn a_child_its_parent_let_go_of_is_told_only_until_the_parents_next_head() {
    let (parent, child, other) = (Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(3));
    let head = |of: u8| Some(CommitId::from_hash(be_lib_parts::Hash::of(&[of])));
    let new = Node {
        parent: Some(BlockParent::Block(parent)),
        unplaced: Some(Unplaced { over: head(1) }),
        ..node(child)
    };
    let mut graph = Graph::default();
    let nodes = [(parent, 1), (other, 2)].map(|(id, of)| Node {
        head: head(of),
        ..node(id)
    });
    listed(&mut graph, [nodes.to_vec(), vec![new.clone()]].concat(), 1);
    let let_go = |graph: &mut Graph| {
        graph.refer(parent, vec![child]);
        assert_eq!(graph.deletions().root(child), None);
        graph.refer(parent, Vec::new());
        assert_eq!(graph.deletions().root(child), Some(child));
        assert_eq!(graph.let_go.len(), 1);
    };

    let_go(&mut graph);
    graph.set_head(parent, head(3));
    assert!(graph.let_go.is_empty());
    assert_eq!(graph.deletions().root(child), Some(child));

    graph.set_head(parent, head(1));
    let_go(&mut graph);
    graph.put(
        Node {
            parent: Some(BlockParent::Block(other)),
            changed: 2,
            ..new
        },
        2,
    );
    assert!(graph.let_go.is_empty());
}

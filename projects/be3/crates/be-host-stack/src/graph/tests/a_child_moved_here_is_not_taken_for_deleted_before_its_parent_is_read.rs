use super::*;

/// As after a restart offline: the server never heard of the move, so what it said of the child
/// (`held`) is of where it was, and the parent's own head, which lists it, is not read yet.
#[test]
fn a_child_moved_here_is_not_taken_for_deleted_before_its_parent_is_read() {
    let (parent, child) = (Uuid::from_u128(1), Uuid::from_u128(2));
    let head = |of: u8| CommitId::from_hash(be_lib_parts::Hash::of(&[of]));
    let folder = Node {
        head: Some(head(2)),
        ..node(parent)
    };
    let moved = Node {
        parent: Some(BlockParent::Block(parent)),
        unplaced: Some(Unplaced {
            over: Some(head(1)),
        }),
        held: false,
        ..node(child)
    };
    let mut graph = Graph::default();
    listed(&mut graph, vec![folder, moved], 1);
    assert_eq!(graph.deletions().root(child), None);

    graph.read_references(parent, head(2), Vec::new());
    assert_eq!(graph.deletions().root(child), Some(child));
}

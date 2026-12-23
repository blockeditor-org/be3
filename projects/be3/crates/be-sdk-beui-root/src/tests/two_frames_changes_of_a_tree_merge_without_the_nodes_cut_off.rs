use super::*;
use beui_core::accesskit::{Node, NodeId, Role, TreeId};

/// Each node with its children.
fn update(nodes: &[(u64, &[u64])]) -> TreeUpdate {
    let node = |(id, children): &(u64, &[u64])| {
        let mut node = Node::new(Role::GenericContainer);
        node.set_children(children.iter().map(|id| NodeId(*id)).collect::<Vec<_>>());
        (NodeId(*id), node)
    };
    TreeUpdate {
        nodes: nodes.iter().map(node).collect(),
        tree: None,
        tree_id: TreeId::ROOT,
        focus: NodeId(1),
    }
}

fn nodes(update: &TreeUpdate) -> Vec<(u64, Vec<u64>)> {
    let mut nodes: Vec<_> = update
        .nodes
        .iter()
        .map(|(id, node)| (id.0, node.children().iter().map(|child| child.0).collect()))
        .collect();
    nodes.sort();
    nodes
}

#[test]
fn two_frames_changes_of_a_tree_merge_without_the_nodes_cut_off() {
    let opened = update(&[(1, &[2, 3, 6]), (3, &[4, 5]), (4, &[]), (5, &[]), (6, &[])]);
    let closed = update(&[(1, &[2, 6]), (2, &[5])]);
    assert_eq!(
        nodes(&merged(opened, closed)),
        [(1, vec![2, 6]), (2, vec![5]), (5, vec![]), (6, vec![])],
        "3 closed with the 4 it held, while 5 moved to 2"
    );
}

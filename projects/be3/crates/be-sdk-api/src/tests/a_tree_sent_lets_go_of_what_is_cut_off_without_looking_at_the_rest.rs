use super::*;
use accesskit::{Node, NodeId, Role, Tree, TreeId, TreeUpdate};

fn update(nodes: &[(u64, &[u64])], root: Option<u64>) -> TreeUpdate {
    let node = |children: &[u64]| {
        let mut node = Node::new(Role::GenericContainer);
        node.set_children(children.iter().copied().map(NodeId).collect::<Vec<_>>());
        node
    };
    TreeUpdate {
        nodes: nodes
            .iter()
            .map(|(id, children)| (NodeId(*id), node(children)))
            .collect(),
        tree: root.map(|root| Tree::new(NodeId(root))),
        tree_id: TreeId::ROOT,
        focus: NodeId(1),
    }
}

fn held(sent: &SentTree) -> Vec<u64> {
    let mut held: Vec<u64> = sent.nodes.keys().map(|id| id.0).collect();
    held.sort_unstable();
    held
}

#[test]
fn a_tree_sent_lets_go_of_what_is_cut_off_without_looking_at_the_rest() {
    const ROWS: u64 = 1_000;
    let mut sent = SentTree::default();
    let rows: Vec<u64> = (1_000..1_000 + ROWS).collect();
    let mut nodes: Vec<(u64, &[u64])> =
        vec![(1, &[2, 3]), (2, &rows), (3, &[4]), (4, &[5]), (5, &[])];
    nodes.extend(rows.iter().map(|row| (*row, &[][..])));
    sent.describe(update(&nodes, Some(1)));
    assert_eq!(held(&sent).len() as u64, ROWS + 5);

    // 5 moves from under 4 to beside it, and 4 goes: only what was under 3 is looked at.
    sent.looked_at = 0;
    sent.describe(update(&[(3, &[5])], None));
    assert!(sent.looked_at <= 3, "looked at {}", sent.looked_at);
    assert_eq!(held(&sent).len() as u64, ROWS + 4, "4 is let go of, 5 kept");

    // A node taken by another whose own parent is not sent again stays.
    sent.describe(update(&[(3, &[1_500])], None));
    sent.describe(update(&[(2, &[1_000])], None));
    assert_eq!(held(&sent), [1, 2, 3, 1_000, 1_500]);

    // Another root lets go of all that is not under it.
    sent.describe(update(&[(9, &[3]), (3, &[])], Some(9)));
    assert_eq!(held(&sent), [3, 9]);
}

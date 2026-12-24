use super::*;
use beui_core::accesskit::{Node, NodeId, Rect as AccessRect, Role, Tree, TreeId, TreeUpdate};

/// Each node with where it is across, and its children.
fn update(nodes: &[(u64, [f64; 2], &[u64])]) -> TreeUpdate {
    let node = |(id, [left, right], children): &(u64, [f64; 2], &[u64])| {
        let mut node = Node::new(Role::GenericContainer);
        node.set_bounds(AccessRect::new(*left, 0.0, *right, 10.0));
        node.set_children(children.iter().map(|id| NodeId(*id)).collect::<Vec<_>>());
        (NodeId(*id), node)
    };
    TreeUpdate {
        nodes: nodes.iter().map(node).collect(),
        tree: Some(Tree::new(NodeId(1))),
        tree_id: TreeId::ROOT,
        focus: NodeId(5),
    }
}

/// The nodes `update` changed with their children, and its focus.
fn changed(update: &Option<TreeUpdate>) -> Option<(Vec<(u64, Vec<u64>)>, u64)> {
    let update = update.as_ref()?;
    let nodes = update.nodes.iter();
    let mut nodes: Vec<_> = nodes
        .map(|(id, node)| (id.0, node.children().iter().map(|child| child.0).collect()))
        .collect();
    nodes.sort();
    Some((nodes, update.focus.0))
}

#[test]
fn a_tree_is_cut_among_the_surfaces_its_document_is_drawn_on() {
    let side = |left: f32| Rect::from_min_size(Pos2::new(left, 0.0), vec2(100.0, 10.0));
    let mut described = Described::default();
    let (mut first, mut second) = (Heard::default(), Heard::default());
    let mut cut = |described: &mut Described| {
        let shown = [
            (side(0.0), 1.0, &mut first),
            (side(100.0), 2.0, &mut second),
        ];
        let updates = described.cut(shown);
        [changed(&updates[0]), changed(&updates[1])]
    };

    described.hear(update(&[
        (1, [0.0, 200.0], &[2]),
        (2, [0.0, 200.0], &[3, 4, 5]),
        (3, [0.0, 20.0], &[]),
        (4, [70.0, 110.0], &[]),
        (5, [120.0, 160.0], &[]),
    ]));
    assert_eq!(
        cut(&mut described),
        [
            Some((
                vec![(1, vec![2]), (2, vec![3, 4]), (3, vec![]), (4, vec![])],
                1
            )),
            Some((vec![(1, vec![2]), (2, vec![5]), (5, vec![])], 5)),
        ],
        "what holds both is in both, the rest where its middle is"
    );

    described.hear(update(&[(4, [90.0, 130.0], &[])]));
    assert_eq!(
        cut(&mut described),
        [
            Some((vec![(2, vec![3])], 1)),
            Some((vec![(2, vec![4, 5]), (4, vec![])], 5)),
        ],
        "one moved past the edge leaves the first for the second"
    );

    described.hear(update(&[(3, [0.0, 30.0], &[])]));
    assert_eq!(
        cut(&mut described),
        [Some((vec![(3, vec![])], 1)), None],
        "a change on one says nothing of the other"
    );
}

use accesskit::{Node, NodeId, Rect, Role, Tree, TreeId, TreeUpdate};

use crate::accessibility::LAYER_CLASS;
use crate::program::accessibility_dump::AccessibilityDump;

/// A layer may leave what it is anchored in, never the window: a sheet on its way up holds rows
/// that are yet to show.
#[test]
fn a_layer_past_the_windows_edge_is_told_as_offscreen() {
    let node = |role, y: f64, height: f64, children: &[u64]| {
        let mut node = Node::new(role);
        node.set_bounds(Rect::new(0.0, y, 100.0, y + height));
        node.set_children(children.iter().map(|id| NodeId(*id)).collect::<Vec<_>>());
        node
    };
    let mut layer = node(Role::Dialog, 150.0, 100.0, &[4, 5]);
    layer.set_class_name(LAYER_CLASS);
    let mut dump = AccessibilityDump::new();
    dump.update(TreeUpdate {
        nodes: vec![
            (NodeId(1), node(Role::Window, 0.0, 200.0, &[2])),
            (NodeId(2), node(Role::Pane, 0.0, 50.0, &[3])),
            (NodeId(3), layer),
            (NodeId(4), node(Role::Button, 160.0, 20.0, &[])),
            (NodeId(5), node(Role::Button, 210.0, 20.0, &[])),
        ],
        tree: Some(Tree::new(NodeId(1))),
        tree_id: TreeId::ROOT,
        focus: NodeId(1),
    });
    assert_eq!(
        dump.rendered().text(),
        "Window focused at 0,0 size 100x200\n  Pane at 0,0 size 100x50\n    Dialog at 0,150 size 100x100 partly offscreen\n      Button at 0,160 size 100x20\n      Button at 0,210 size 100x20 offscreen\n"
    );
}

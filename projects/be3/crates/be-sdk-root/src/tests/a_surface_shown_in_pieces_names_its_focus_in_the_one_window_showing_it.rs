use be_lib_layers::WindowLayers;
use be_sdk_api::accesskit::{Node, NodeId, Role, Tree, TreeId, TreeUpdate};

use super::*;

/// The tree of a piece holding one field, which has the focus or not.
fn piece(surface: u32, focused: bool) -> OwnTree {
    let mut root = Node::new(Role::Window);
    root.set_children(vec![NodeId(2)]);
    OwnTree {
        surface,
        serial: 1,
        updates: vec![TreeUpdate {
            nodes: vec![(NodeId(1), root), (NodeId(2), Node::new(Role::TextInput))],
            tree: Some(Tree::new(NodeId(1))),
            tree_id: TreeId::ROOT,
            focus: NodeId(if focused { 2 } else { 1 }),
        }],
    }
}

#[test]
fn a_surface_shown_in_pieces_names_its_focus_in_the_one_window_showing_it() {
    let size = vec2(100.0, 100.0);
    let area = |at: f32| Rect::from_min_size(pos2(at, 0.0), size);
    let windows = [(None, 0.0, 8), (Some(3), 100.0, 9)];
    let mut embedding = Embedding::new(LayerId(5));
    embedding.show_in(
        windows
            .map(|(window, at, _)| DisplayWindow {
                window,
                area: area(at),
            })
            .into(),
    );
    embedding.show_pieces(
        7,
        windows
            .map(|(window, at, surface)| Piece {
                window,
                surface,
                size: (100, 100),
                area: area(at),
            })
            .into(),
    );
    embedding.drew(LayerList {
        windows: vec![WindowLayers {
            window: None,
            layers: vec![Layer {
                id: LayerId(5),
                surface: Surface::Root(7),
                size: (200, 100),
                clip: Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 100.0)),
                ..shown_at((0.0, 0.0), 1.0)
            }],
        }],
    });
    embedding.focus(None, Some(LayerId(5)));
    set_describing(true);
    embedding.own_described(vec![piece(8, false), piece(9, true)]);
    let focused = windows.map(|(window, ..)| {
        let tree = embedding.describe(window, size).expect("a tree");
        let mut nodes = tree.nodes.iter();
        let (_, node) = nodes.find(|(id, _)| *id == tree.focus).expect("its focus");
        node.role()
    });
    set_describing(false);
    assert_eq!(focused, [Role::Window, Role::TextInput]);
}

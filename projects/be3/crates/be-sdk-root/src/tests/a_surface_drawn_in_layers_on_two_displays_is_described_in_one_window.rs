use be_lib_layers::WindowLayers;
use be_sdk_api::accesskit::{Node, NodeId, Role, Tree, TreeId, TreeUpdate};

use super::*;

#[test]
fn a_surface_drawn_in_layers_on_two_displays_is_described_in_one_window() {
    // The root's own surface 7, mostly on the first display, with an overlay of it on the second.
    let size = vec2(100.0, 100.0);
    let mut embedding = Embedding::new(LayerId(0));
    embedding.show_in(vec![
        DisplayWindow {
            window: None,
            area: Rect::from_min_size(pos2(0.0, 0.0), size),
        },
        DisplayWindow {
            window: Some(3),
            area: Rect::from_min_size(pos2(100.0, 0.0), size),
        },
    ]);
    let layers = [(5, 0.0), (6, 120.0)].into_iter().map(|(id, x)| Layer {
        id: LayerId(id),
        surface: Surface::Root(7),
        size: (80, 80),
        clip: Rect::from_min_size(pos2(0.0, 0.0), vec2(80.0, 80.0)),
        ..shown_at((x, 0.0), 1.0)
    });
    embedding.drew(LayerList {
        windows: vec![WindowLayers {
            window: None,
            layers: layers.collect(),
        }],
    });
    let update = TreeUpdate {
        nodes: vec![(NodeId(1), Node::new(Role::Window))],
        tree: Some(Tree::new(NodeId(1))),
        tree_id: TreeId::ROOT,
        focus: NodeId(1),
    };
    set_describing(true);
    embedding.own_described(vec![OwnTree {
        surface: 7,
        serial: 1,
        updates: vec![update],
    }]);
    let panes = [None, Some(3)].map(|window| {
        let tree = embedding.describe(window, size);
        let tree = tree.expect("a tree while the host asks for one");
        let (_, node) = &tree.nodes[0];
        node.children().len()
    });
    set_describing(false);
    assert_eq!(panes, [1, 0], "all of it in the window of its first layer");
}

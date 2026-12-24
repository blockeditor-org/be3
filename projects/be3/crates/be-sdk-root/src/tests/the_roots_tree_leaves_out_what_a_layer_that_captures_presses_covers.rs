use be_lib_layers::WindowLayers;
use be_sdk_api::accesskit::{Node, NodeId, Role, Tree, TreeId, TreeUpdate};

use super::*;

const SESSION: u32 = 7;
const LOCK: u32 = 8;

fn described(serial: u64) -> Vec<OwnTree> {
    let tree = |surface, label: &str| {
        let mut window = Node::new(Role::Window);
        window.set_children(vec![NodeId(2)]);
        let mut shown = Node::new(Role::Label);
        shown.set_label(label);
        OwnTree {
            surface,
            serial,
            updates: vec![TreeUpdate {
                nodes: vec![(NodeId(1), window), (NodeId(2), shown)],
                tree: Some(Tree::new(NodeId(1))),
                tree_id: TreeId::ROOT,
                focus: NodeId(1),
            }],
        }
    };
    vec![tree(SESSION, "Session"), tree(LOCK, "Lock")]
}

fn drawn(embedding: &mut Embedding, locked: bool) -> Vec<String> {
    let layer = |id, surface, captures| {
        let mut layer = shown_at((0.0, 0.0), 1.0);
        layer.id = LayerId(id);
        layer.surface = Surface::Root(surface);
        layer.input.captures = captures;
        layer
    };
    let mut layers = vec![layer(1, SESSION, false)];
    layers.extend(locked.then(|| layer(2, LOCK, true)));
    embedding.drew(LayerList {
        windows: vec![WindowLayers {
            window: None,
            layers,
        }],
    });
    let tree = embedding
        .describe(None, vec2(100.0, 100.0))
        .expect("a tree while the host asks for one");
    let labels = tree
        .nodes
        .iter()
        .filter_map(|(_, node)| Some(node.label()?.to_owned()));
    labels.collect()
}

/// What the lock screen covers is no stranger's to hear: it is out of the tree while locked, and
/// whole again after.
#[test]
fn the_roots_tree_leaves_out_what_a_layer_that_captures_presses_covers() {
    let mut embedding = Embedding::new(LayerId(0));
    set_describing(true);
    embedding.own_described(described(1));
    assert_eq!(drawn(&mut embedding, false), ["Session"]);
    assert_eq!(drawn(&mut embedding, true), ["Lock"]);
    assert_eq!(drawn(&mut embedding, false), ["Session"]);
}

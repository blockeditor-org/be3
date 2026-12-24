use be_lib_layers::WindowLayers;
use be_sdk_api::accesskit::{
    Action, ActionRequest, Affine as AccessAffine, Node, NodeId, Rect as AccessRect, Role, Tree,
    TreeId, TreeUpdate,
};

use super::*;

/// The root's own surface 7, holding a button whose id in its document is 2.
fn own_tree() -> Vec<OwnTree> {
    let mut window = Node::new(Role::Window);
    window.set_transform(AccessAffine::scale(2.0));
    window.set_children(vec![NodeId(2)]);
    let mut button = Node::new(Role::Button);
    button.set_bounds(AccessRect::new(4.0, 6.0, 12.0, 14.0));
    vec![OwnTree {
        surface: 7,
        serial: 1,
        updates: vec![TreeUpdate {
            nodes: vec![(NodeId(1), window), (NodeId(2), button)],
            tree: Some(Tree::new(NodeId(1))),
            tree_id: TreeId::ROOT,
            focus: NodeId(2),
        }],
    }]
}

fn request(target: NodeId) -> ActionRequest {
    ActionRequest {
        action: Action::Focus,
        target_tree: TreeId::ROOT,
        target_node: target,
        data: None,
    }
}

/// An assistive technology's action on a node of the tree the root gave its host goes back to
/// where the node is, in its own ids: here a surface of the root's own, whose button's id in the
/// tree is not the one its document gave it, and which takes the keyboard for a focus.
#[test]
fn an_action_on_a_node_of_the_roots_tree_goes_to_its_own_surface_in_its_ids() {
    let mut embedding = Embedding::new(LayerId(0));
    let mut layer = shown_at((10.0, 20.0), 2.0);
    layer.id = LayerId(5);
    layer.surface = Surface::Root(7);
    layer.input.focuses = true;
    let drawn = |layers| LayerList {
        windows: vec![WindowLayers {
            window: None,
            layers,
        }],
    };
    embedding.drew(drawn(vec![layer.clone()]));
    set_describing(true);
    embedding.own_described(own_tree());
    let tree = embedding
        .describe(None, vec2(100.0, 100.0))
        .expect("a tree while the host asks for one");
    let (button, _) = tree
        .nodes
        .iter()
        .find(|(_, node)| node.role() == Role::Button)
        .expect("the button is in the tree");
    assert_ne!(
        *button,
        NodeId(2),
        "the tree gives the button an id of its own"
    );

    match embedding.act(None, request(*button)) {
        Acted::Own(7, request, _) => assert_eq!(request.target_node, NodeId(2)),
        acted => panic!("the action goes to surface 7's button, not {acted:?}"),
    }
    assert_eq!(
        embedding.focused(None).map(|layer| layer.id),
        Some(LayerId(5)),
        "focusing it moves the keyboard to the surface's layer first"
    );
    assert!(
        matches!(
            embedding.act(None, request(NodeId(999_999))),
            Acted::Nothing
        ),
        "an id the tree does not hold reaches nothing"
    );

    let mut lock = shown_at((0.0, 0.0), 1.0);
    lock.id = LayerId(6);
    lock.input.captures = true;
    embedding.drew(drawn(vec![layer, lock]));
    assert!(
        matches!(embedding.act(None, request(*button)), Acted::Nothing),
        "nor does one on the button once the lock screen is over it"
    );
}

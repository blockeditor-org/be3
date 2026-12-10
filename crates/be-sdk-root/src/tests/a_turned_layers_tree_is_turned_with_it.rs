use be_lib_layers::WindowLayers;
use be_sdk_api::accesskit::{Node, NodeId, Point, Role, Tree, TreeId, TreeUpdate};

use super::*;

#[test]
fn a_turned_layers_tree_is_turned_with_it() {
    // The root's own surface 7, turned a quarter clockwise about its top left at 50, 10.
    let mut embedding = Embedding::new(LayerId(0));
    let mut layer = shown_at((0.0, 0.0), 1.0);
    layer.id = LayerId(5);
    layer.surface = Surface::Root(7);
    layer.transform = Affine::from_axes(vec2(0.0, 1.0), vec2(-1.0, 0.0), pos2(50.0, 10.0));
    embedding.drew(LayerList {
        windows: vec![WindowLayers {
            window: None,
            layers: vec![layer.clone()],
        }],
    });
    let mut window = Node::new(Role::Window);
    window.set_children(vec![NodeId(2)]);
    let update = TreeUpdate {
        nodes: vec![
            (NodeId(1), window),
            (NodeId(2), Node::new(Role::ScrollView)),
        ],
        tree: Some(Tree::new(NodeId(1))),
        tree_id: TreeId::ROOT,
        focus: NodeId(2),
    };
    set_describing(true);
    let tree = embedding
        .describe(
            None,
            vec2(100.0, 100.0),
            vec![OwnTree {
                surface: 7,
                serial: 1,
                update: Some(update),
            }],
        )
        .expect("a tree while the host asks for one");
    set_describing(false);
    let (_, root_node) = tree
        .nodes
        .iter()
        .find(|(_, node)| node.role() == Role::GenericContainer && node.transform().is_some())
        .expect("the surface's root is sent");
    let placed = *root_node.transform().unwrap();
    for (x, y) in [(0.0, 0.0), (10.0, 0.0), (0.0, 20.0)] {
        let drawn = layer.transform.apply(pos2(x, y));
        let described = placed * Point::new(x.into(), y.into());
        assert!(
            (described.x - f64::from(drawn.x)).abs() < 1e-4
                && (described.y - f64::from(drawn.y)).abs() < 1e-4,
            "its point {x}, {y} is described where it is drawn, {drawn:?}: {described:?}"
        );
    }

    // A point to scroll to, in the window's terms, reaches the surface in its own.
    let (scroll, _) = tree
        .nodes
        .iter()
        .find(|(_, node)| node.role() == Role::ScrollView)
        .expect("the scroll view is sent");
    let request = be_sdk_api::accesskit::ActionRequest {
        action: be_sdk_api::accesskit::Action::ScrollToPoint,
        target_tree: TreeId::ROOT,
        target_node: *scroll,
        data: Some(be_sdk_api::accesskit::ActionData::ScrollToPoint(
            Point::new(40.0, 30.0),
        )),
    };
    let Acted::Own(7, request, _) = embedding.act(None, request) else {
        panic!("the action goes to the surface");
    };
    let Some(be_sdk_api::accesskit::ActionData::ScrollToPoint(point)) = request.data else {
        panic!("it still scrolls to a point");
    };
    assert!(
        (point.x - 20.0).abs() < 1e-4 && (point.y - 10.0).abs() < 1e-4,
        "the window's 40, 30 is the surface's 20, 10: {point:?}"
    );
}

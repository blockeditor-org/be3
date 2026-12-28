use super::*;
use crate::reactive::*;
use accesskit::{Action, Node, Role};

#[component]
fn Told(children: NodeId) -> NodeId {
    component_accessibility(Prop::Static(Node::new(Role::Button)));
    children
}

/// What a control says it can do is read from all it holds, shown or not: here from a closed layer.
#[test]
fn a_control_is_told_what_can_be_focused_in_a_layer_not_shown() {
    let _root = crate::reactive::RootScope::new();
    let held = std::cell::Cell::new(None);
    let document = build_node(|| {
        let control = beui_core::current::with_document(|document| {
            let control = document.create_list(Direction::Vertical, 0.0);
            let layer =
                document.create_overlay(OverlayAnchor::Node(NodeRef::new()), Placement::Center);
            let list = document.create_list(Direction::Vertical, 0.0);
            document.set_overlay_content(layer, Some(list.id()));
            document.append_child(control, layer.id(), ItemSize::Intrinsic);
            held.set(Some(list));
            control.id()
        });
        view! {
            <Told>{control}</Told>
        }
    });
    let held = held.get().unwrap();
    let mut harness = Harness::new(document);
    let focuses = |harness: &mut Harness| {
        harness.frame(Vec::new());
        let nodes = harness.accessible();
        let control = nodes.iter().find(|node| node.role() == Role::Button);
        control.unwrap().supports_action(Action::Focus)
    };
    assert!(!focuses(&mut harness));

    let document = harness.document_mut();
    let focusable = document.create_interactive(true);
    document.append_child(held, focusable.id(), ItemSize::Intrinsic);
    assert!(focuses(&mut harness), "once there is one in it");

    harness.document_mut().remove_child(held, focusable.id());
    assert!(!focuses(&mut harness), "once it is gone");
}

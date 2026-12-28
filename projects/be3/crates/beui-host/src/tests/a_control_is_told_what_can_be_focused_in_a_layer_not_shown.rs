use super::*;
use crate::native::Document;
use accesskit::{Action, Node, Role};

/// What a control says it can do is read from all it holds, shown or not: here from a closed layer.
#[test]
fn a_control_is_told_what_can_be_focused_in_a_layer_not_shown() {
    let mut document = Document::new();
    let control = document.create_list(Direction::Vertical, 0.0);
    document.set_accessibility(control.id(), Node::new(Role::Button), 0);
    let layer = document.create_overlay(OverlayAnchor::Node(NodeRef::new()), Placement::Center);
    let held = document.create_list(Direction::Vertical, 0.0);
    document.set_overlay_content(layer, Some(held.id()));
    document.append_child(control, layer.id(), ItemSize::Intrinsic);
    document.set_root(control.id());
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

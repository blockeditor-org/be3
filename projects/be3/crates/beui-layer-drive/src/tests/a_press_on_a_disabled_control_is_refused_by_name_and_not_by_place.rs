use std::rc::Rc;

use accesskit::{Node, NodeId, Role, Tree, TreeId, TreeUpdate};
use beui_core::program::accessibility_dump::AccessibilityDump;

use crate::target::check_enabled;

/// A press on a disabled control would do nothing, so it is refused, saying which control that is.
/// A place is pressed whatever is there, and a disabled text area leaves its presses to what is
/// around it.
#[test]
fn a_press_on_a_disabled_control_is_refused_by_name_and_not_by_place() {
    let node = |role: Role, label: &str, disabled: bool| {
        let mut node = Node::new(role);
        node.set_label(label);
        node.set_bounds(accesskit::Rect::new(0.0, 0.0, 80.0, 40.0));
        if disabled {
            node.set_disabled();
        }
        node
    };
    let mut root = node(Role::Window, "Window", false);
    root.set_children([NodeId(1), NodeId(2), NodeId(3)]);
    let mut dump = AccessibilityDump::new();
    dump.update(TreeUpdate {
        nodes: vec![
            (NodeId(0), root),
            (NodeId(1), node(Role::Button, "Save", false)),
            (NodeId(2), node(Role::Button, "Off", true)),
            (NodeId(3), node(Role::MultilineTextInput, "Note", true)),
        ],
        tree: Some(Tree::new(NodeId(0))),
        tree_id: TreeId::ROOT,
        focus: NodeId(0),
    });
    let rendered = dump.rendered();
    let lines: &[Rc<_>] = rendered.lines();
    for pressed in ["\"Save\"", "\"Note\"", "10,10"] {
        assert_eq!(check_enabled(pressed, lines), Ok(()), "{pressed}");
    }
    let refused = check_enabled("\"Off\"", lines).unwrap_err();
    assert!(refused.contains("Button \"Off\" disabled"), "{refused}");
}

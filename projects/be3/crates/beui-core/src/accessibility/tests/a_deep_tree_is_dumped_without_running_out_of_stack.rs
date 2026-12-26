use super::*;
use crate::program::accessibility_dump::AccessibilityDump;

/// How deep the tree goes: far past what a walk on the thread's stack survives.
const DEPTH: u64 = 200_000;

#[test]
fn a_deep_tree_is_dumped_without_running_out_of_stack() {
    // An app's tree, grafted into the window's, may be as deep as it likes: the tree drive
    // reads walks it with a stack of its own.
    let mut nodes: Vec<(AccessNodeId, Node)> = (0..DEPTH)
        .map(|id| {
            let mut node = Node::new(Role::Group);
            node.set_children(vec![AccessNodeId(id + 1)]);
            (AccessNodeId(id), node)
        })
        .collect();
    let mut bottom = Node::new(Role::Button);
    bottom.set_label("Bottom");
    nodes.push((AccessNodeId(DEPTH), bottom));
    let mut dump = AccessibilityDump::new();
    dump.update(TreeUpdate {
        nodes,
        tree: Some(accesskit::Tree::new(AccessNodeId(0))),
        tree_id: accesskit::TreeId::ROOT,
        focus: AccessNodeId(0),
    });
    let rendered = dump.rendered();
    assert!(rendered.lines().iter().any(|line| line.label == "Bottom"));
}

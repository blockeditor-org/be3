use super::*;

#[test]
fn a_root_that_is_a_text_run_is_never_one_to_another_node() {
    // The app's root is sent as a container, whatever its role: a selection naming it, or a
    // line link to it, would have AccessKit read text it does not have, so neither is sent.
    let mut root = run("ab");
    root.set_label("Root");
    root.set_children(vec![NodeId(2)]);
    let at = be_sdk_api::accesskit::TextPosition {
        node: NodeId(1),
        character_index: 1,
    };
    root.set_text_selection(be_sdk_api::accesskit::TextSelection {
        anchor: at,
        focus: at,
    });
    let mut child = labelled(Role::Label, "Child");
    child.set_children(vec![NodeId(3)]);
    child.set_text_selection(be_sdk_api::accesskit::TextSelection {
        anchor: at,
        focus: at,
    });
    let mut text = run("cd");
    text.set_previous_on_line(NodeId(1));
    let mut graft = Graft::new(6);
    graft
        .update(update(vec![(1, root), (2, child), (3, text)], Some(1), 1))
        .expect("a label under a run is a tree");
    let mut consumer = Consumer::new();
    let tree = consumer.take(&mut graft);
    for node in walked(tree) {
        assert!(node.text_selection().is_none(), "no selection names the root");
        if node.supports_text_ranges() {
            let _ = node.document_start().backward_to_line_start();
        }
    }
    let child = labelled_in(tree, "Child");
    assert_eq!(
        child.document_start().backward_to_line_start().to_global_usv_index(),
        0,
        "the child's line starts in itself"
    );
}

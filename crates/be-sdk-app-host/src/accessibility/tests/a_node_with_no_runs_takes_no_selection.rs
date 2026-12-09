use super::*;
use be_sdk_api::accesskit::Action;

#[test]
fn a_node_with_no_runs_takes_no_selection() {
    // Android walks the text of a node that says it takes a selection, its own or its parent's
    // for its children, reading its first run: a node with no runs under it says neither.
    let mut group = parent(Role::Group, &[3]);
    group.set_label("Group");
    group.add_action(Action::SetTextSelection);
    group.add_child_action(Action::SetTextSelection);
    let mut name = input("Name", &[5], 0);
    name.add_action(Action::SetTextSelection);
    let mut graft = Graft::new(6);
    graft
        .update(
            update(
                vec![
                    (1, parent(Role::Window, &[2, 4])),
                    (2, group),
                    (3, labelled(Role::Button, "Button")),
                    (4, name),
                    (5, run("ab")),
                ],
                Some(1),
                1,
            ),
            &[],
        )
        .expect("a group and an input are a tree");
    let mut consumer = Consumer::new();
    let tree = consumer.take(&mut graft);
    let takes = |label: &str| {
        labelled_in(tree, label)
            .supports_action(Action::SetTextSelection, &accesskit_consumer::common_filter)
    };
    assert!(!takes("Group"), "a group with no runs takes no selection");
    assert!(!takes("Button"), "nor does a child it said would");
    assert!(takes("Name"), "an input with a run does");
}

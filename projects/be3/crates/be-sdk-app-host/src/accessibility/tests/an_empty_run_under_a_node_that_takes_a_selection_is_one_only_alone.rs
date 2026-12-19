use super::*;

#[test]
fn an_empty_run_under_a_node_that_takes_a_selection_is_one_only_alone() {
    // Android walks the text of a node that takes a selection as it walks an input's: an empty
    // run there among others is sent as a container too, or a step back loops.
    let mut group = parent(Role::Group, &[2, 3, 4]);
    group.set_label("Group");
    group.add_action(be_sdk_api::accesskit::Action::SetTextSelection);
    let mut graft = Graft::new(6);
    graft
        .update(
            update(
                vec![
                    (1, parent(Role::Window, &[5])),
                    (5, group),
                    (2, run("a")),
                    (3, run("")),
                    (4, run("b")),
                ],
                Some(1),
                1,
            ),
            &[],
        )
        .expect("a group over runs is a tree");
    let mut consumer = Consumer::new();
    let tree = consumer.take(&mut graft);
    let group = labelled_in(tree, "Group");
    let runs: Vec<_> = walked(tree)
        .into_iter()
        .filter(|node| node.role() == Role::TextRun)
        .collect();
    assert_eq!(runs.len(), 2, "the empty run is sent as a container");
    assert!(
        group.supports_action(
            be_sdk_api::accesskit::Action::SetTextSelection,
            &accesskit_consumer::common_filter
        ),
        "the group, which has runs, still takes a selection"
    );
}

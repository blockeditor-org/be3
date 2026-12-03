use super::*;

#[test]
fn an_empty_run_is_one_only_alone_in_its_text() {
    // AccessKit steps from run to run without a bound and never past an empty one: before an
    // empty run it loops, and back from the start of the next it reads past the start. An empty
    // run is sent as one only as the one run of the text that holds it, else as a container.
    let mut caret = input("Name", &[2, 3], 0);
    caret.set_text_selection(be_sdk_api::accesskit::TextSelection {
        anchor: be_sdk_api::accesskit::TextPosition {
            node: NodeId(3),
            character_index: 0,
        },
        focus: be_sdk_api::accesskit::TextPosition {
            node: NodeId(3),
            character_index: 0,
        },
    });
    let mut graft = Graft::new(6);
    graft
        .update(update(
            vec![
                (1, parent(Role::Window, &[4, 5])),
                (4, caret),
                (2, run("")),
                (3, run("ab")),
                (5, input("Empty", &[6], 0)),
                (6, run("")),
            ],
            Some(1),
            1,
        ))
        .expect("inputs over runs are a tree");
    let mut consumer = Consumer::new();
    let tree = consumer.take(&mut graft);
    let name = labelled_in(tree, "Name");
    let caret = name
        .text_selection_focus()
        .expect("the caret is in the run with text");
    assert_eq!(caret.backward_to_line_start().to_global_usv_index(), 0);
    assert_eq!(caret.backward_to_paragraph_start().to_global_usv_index(), 0);
    assert!(
        caret.is_document_start(),
        "nothing comes before the caret, which a step back checks first"
    );
    assert_eq!(name.document_range().text(), "ab");
    let empty = labelled_in(tree, "Empty");
    assert_eq!(
        empty.document_range().text(),
        "",
        "an empty run alone in its input is one"
    );
}

#[test]
fn an_empty_run_under_a_node_that_takes_a_selection_is_one_only_alone() {
    // Android walks the text of a node that takes a selection as it walks an input's: an empty
    // run there among others is sent as a container too, or a step back loops.
    let mut group = parent(Role::Group, &[2, 3, 4]);
    group.set_label("Group");
    group.add_action(be_sdk_api::accesskit::Action::SetTextSelection);
    let mut graft = Graft::new(6);
    graft
        .update(update(
            vec![
                (1, parent(Role::Window, &[5])),
                (5, group),
                (2, run("a")),
                (3, run("")),
                (4, run("b")),
            ],
            Some(1),
            1,
        ))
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

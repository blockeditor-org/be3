use super::*;

/// A run over `text` whose line goes on to `next` and back to `previous`.
fn linked(text: &str, next: Option<u64>, previous: Option<u64>) -> Node {
    let mut node = run(text);
    if let Some(next) = next {
        node.set_next_on_line(NodeId(next));
    }
    if let Some(previous) = previous {
        node.set_previous_on_line(NodeId(previous));
    }
    node
}

#[test]
fn line_links_that_loop_or_name_no_run_are_left_out() {
    // A run's line links are followed to a line's ends without a bound, and a link to a node
    // that is not a run reaches for text it lacks: only a link onwards in the tree to a run
    // (back, for the one before) is sent, so following them ends.
    let mut graft = Graft::new(6);
    graft
        .update(
            update(
                vec![
                    (1, parent(Role::Window, &[2])),
                    (2, input("Line", &[3, 4], 1)),
                    (3, linked("ab", Some(4), None)),
                    (4, linked("cd", None, Some(3))),
                ],
                Some(1),
                1,
            ),
            &[],
        )
        .expect("two runs on one line are a tree");
    graft
        .update(
            update(
                vec![
                    (1, parent(Role::Window, &[2, 5])),
                    (5, labelled(Role::Label, "Aside")),
                ],
                None,
                1,
            ),
            &[],
        )
        .expect("a label beside them is a tree");
    let mut consumer = Consumer::new();
    let tree = consumer.take(&mut graft);
    let line = labelled_in(tree, "Line");
    assert_eq!(
        line.document_start()
            .forward_to_line_end()
            .to_global_usv_index(),
        4,
        "the line runs over both runs"
    );

    graft
        .update(
            update(
                vec![
                    (3, linked("ab", Some(4), Some(4))),
                    (4, linked("cd", Some(3), Some(5))),
                ],
                None,
                1,
            ),
            &[],
        )
        .expect("runs linked in a loop, and to a label, are a tree");
    let tree = consumer.take(&mut graft);
    let line = labelled_in(tree, "Line");
    let end = line.document_start().forward_to_line_end();
    let start = line.document_end().backward_to_line_start();
    assert_eq!(end.to_global_usv_index(), 4, "the line still ends");
    assert_eq!(
        start.to_global_usv_index(),
        2,
        "and starts where the second run's link back, which names the label, is left out"
    );
}

use super::*;

/// A window (1) holding a text input (2) whose paragraph (4) holds a run (3), "ab", the input
/// selecting its first character.
fn noted() -> (Graft, Consumer) {
    let mut note = input("Note", &[3], 1);
    note.set_children(vec![NodeId(4)]);
    let mut graft = Graft::new(6);
    graft
        .update(
            update(
                vec![
                    (1, parent(Role::Window, &[2])),
                    (2, note),
                    (4, parent(Role::Paragraph, &[3])),
                    (3, run("ab")),
                ],
                Some(1),
                1,
            ),
            &[],
        )
        .expect("a text input over a run is a tree");
    let mut consumer = Consumer::new();
    let tree = consumer.take(&mut graft);
    let note = labelled_in(tree, "Note");
    let selection = note
        .text_selection()
        .expect("the input's selection is sent");
    assert_eq!(selection.text(), "a");
    assert_eq!(selection.end().to_global_usv_index(), 1);
    (graft, consumer)
}

#[test]
fn a_selection_that_no_longer_ends_in_its_runs_is_left_out() {
    // A text selection names runs under its node, which later updates may change without
    // sending the node again: what is sent is decided against the tree as it then is, as
    // AccessKit panics reading a selection whose ends are not runs under its node.
    let (mut graft, mut consumer) = noted();
    graft
        .update(update(vec![(3, Node::new(Role::Button))], None, 1), &[])
        .expect("a run that becomes a button is a tree");
    let tree = consumer.take(&mut graft);
    assert!(
        labelled_in(tree, "Note").text_selection().is_none(),
        "a selection whose end is no longer a run is left out"
    );

    let (mut graft, mut consumer) = noted();
    graft
        .update(
            update(
                vec![
                    (1, parent(Role::Window, &[2, 5])),
                    (4, parent(Role::Paragraph, &[])),
                    (5, parent(Role::Group, &[3])),
                ],
                None,
                1,
            ),
            &[],
        )
        .expect("a run moved out of the input is a tree");
    let tree = consumer.take(&mut graft);
    let note = labelled_in(tree, "Note");
    assert!(
        note.text_selection().is_none() && note.text_selection_focus().is_none(),
        "a selection whose run moved out from under its node is left out"
    );
}

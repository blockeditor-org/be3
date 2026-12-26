use super::*;

/// A selection of `node`'s, from and to `character_index` in it.
fn selecting(node: &mut Node, at: u64, character_index: usize) {
    let at = be_sdk_api::accesskit::TextPosition {
        node: NodeId(at),
        character_index,
    };
    node.set_text_selection(be_sdk_api::accesskit::TextSelection {
        anchor: at,
        focus: at,
    });
}

#[test]
fn a_root_that_is_a_text_run_is_never_one_to_another_node() {
    // The app's root is sent as a container, whatever its role, and a run's selection that
    // names the run itself has AccessKit read the run's text through itself: neither is sent.
    let mut root = run("ab");
    root.set_label("Root");
    selecting(&mut root, 1, 1);
    let mut graft = Graft::new(6);
    graft
        .update(update(vec![(1, root)], Some(1), 1), &[])
        .expect("a run alone is a tree");
    let mut consumer = Consumer::new();
    let tree = consumer.take(&mut graft);
    for node in walked(tree) {
        assert!(
            node.text_selection().is_none(),
            "no selection names the root"
        );
    }

    let mut text = run("cd");
    text.set_label("Text");
    selecting(&mut text, 3, 1);
    let mut graft = Graft::new(6);
    graft
        .update(
            update(
                vec![
                    (1, parent(Role::Window, &[2])),
                    (2, parent(Role::Label, &[3])),
                    (3, text),
                ],
                Some(1),
                3,
            ),
            &[],
        )
        .expect("a focused run in a label is a tree");
    let tree = consumer_of(&mut graft);
    let text = labelled_in(&tree, "Text");
    assert!(
        text.text_selection().is_none() && text.text_selection_focus().is_none(),
        "a run's selection of itself is left out"
    );
}

fn consumer_of(graft: &mut Graft) -> accesskit_consumer::Tree {
    let mut consumer = Consumer::new();
    consumer.take(graft);
    consumer.tree.expect("taken above")
}

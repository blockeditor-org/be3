use super::*;

/// What a describer sends of a node that changed leaves out what the graft holds of it
/// (`SentTree`): a text area's rows when they stay, and its long value as the edit typing made.
/// The graft makes the node whole again, as it was described.
#[test]
fn a_long_value_typed_into_crosses_as_its_edit() {
    let text = "a line of the text that the area holds\n".repeat(200);
    let area = |value: &str| {
        let mut node = parent(Role::MultilineTextInput, &[2, 3]);
        node.set_value(value);
        node
    };
    let rows = || {
        vec![
            (2, labelled(Role::Label, "first row")),
            (3, labelled(Role::Label, "second row")),
        ]
    };
    let mut sent = be_sdk_api::SentTree::default();
    let mut graft = Graft::new(3);
    let mut nodes = vec![(1, area(&text))];
    nodes.extend(rows());
    let whole = sent
        .describe(update(nodes, Some(1), 1))
        .expect("it is all new");
    assert!(whole.kept.is_empty(), "the first description is whole");
    graft
        .update(whole.tree, &whole.kept)
        .expect("the update is a tree");

    let typed = format!("{}!{}", &text[..40], &text[40..]);
    let now = || {
        update(
            [(1, area(&typed))].into_iter().chain(rows()).collect(),
            Some(1),
            1,
        )
    };
    let edit = sent.describe(now()).expect("it was typed into");
    assert_eq!(sent.describe(now()), None, "all of it is held");
    let tree = edit.tree.clone();
    assert_eq!(tree.nodes.len(), 1, "only the area changed");
    let (_, node) = &tree.nodes[0];
    assert!(node.value().is_none() && node.children().is_empty());
    assert_eq!(
        edit.kept,
        vec![be_sdk_api::accessibility::KeptNode {
            node: 1,
            children: true,
            value: Some(vec![be_sdk_api::accessibility::ValueSplice {
                at: 40,
                removed: 0,
                inserted: "!".to_owned(),
            }]),
        }]
    );
    graft
        .update(tree, &edit.kept)
        .expect("the edit fits what the graft holds");
    assert_eq!(graft.nodes[&NodeId(1)], area(&typed));

    let mut unknown = edit.kept;
    unknown[0].node = 9;
    assert_eq!(
        graft.update(update(vec![(9, area(""))], None, 1), &unknown),
        Err(InvalidTree::KeptUnknown(NodeId(9))),
        "a node the graft never held keeps nothing"
    );
}

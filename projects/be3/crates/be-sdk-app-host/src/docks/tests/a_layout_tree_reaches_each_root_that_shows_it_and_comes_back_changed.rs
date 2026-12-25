use super::*;
use be_sdk_api::{ChildDocks, HeldTree};

fn hear(root: &mut ChildDocks, docks: &mut Docks) {
    for (_, update) in docks.take("shell") {
        root.hear(update);
    }
}

fn nodes(tree: &HeldTree) -> Vec<DockTreeNode> {
    tree.nodes().cloned().collect()
}

#[test]
fn a_layout_tree_reaches_each_root_that_shows_it_and_comes_back_changed() {
    let mut docks = nested();
    let mut root = ChildDocks::default();
    hear(&mut root, &mut docks);
    let trees = root.trees(OUTER_CHILD);
    let of: Vec<_> = (trees.iter())
        .map(|held| (held.joined.owner.clone(), held.joined.tab))
        .collect();
    assert_eq!(of, [(vec![], 100), (vec![INNER_CHILD], 2)]);
    assert_eq!(nodes(&trees[1].tree), nodes(&docks.trees[&INNER]));
    assert_eq!(trees[1].joined.block, INNER_BLOCK.into_bytes());

    // The user moves the inner dock's tab into the outer one's pane.
    let five = DockTreeNode {
        parent: Some(DockParent {
            up: 1,
            id: own("pane"),
        }),
        ..tree(&INNER_TABS)[1].clone()
    };
    let inner = trees[1].joined.tree;
    assert_eq!(root.change(inner, vec![five.clone()], Vec::new()), Ok(true));
    docks.heard("shell", root.take_messages(ROOT));
    let told = docks.take("inner");
    let [(INNER, DockUpdate::Edit(edit))] = told.as_slice() else {
        panic!("its owner alone hears of it: {told:?}");
    };
    assert_eq!((&edit.put, &edit.gone), (&vec![five], &vec![]));
    let tree = &root.trees(OUTER_CHILD)[1].tree;
    assert_eq!(nodes(tree), nodes(&docks.trees[&INNER]));

    // What its owner does since reaches the root as that alone.
    let mut owned = OwnedTree::default();
    owned.change(self::tree(&INNER_TABS), Vec::new()).unwrap();
    owned.hear(edit).unwrap();
    let other = node(
        "six",
        Some("pane"),
        DockNodePlace::At(1),
        DockNodeKind::Tab(DockTabHold::Locked),
    );
    let edit = edits(&mut owned, INNER, vec![other.clone()], Vec::new());
    docks.heard("inner", vec![edit]);
    let told = docks.take("shell");
    let [(ROOT, DockUpdate::ChildEdit(edited))] = told.as_slice() else {
        panic!("the root hears of the node that changed: {told:?}");
    };
    assert_eq!((edited.tree, &edited.edit.put), (inner, &vec![other]));

    docks.forget(INNER);
    hear(&mut root, &mut docks);
    assert_eq!(root.trees(OUTER_CHILD).len(), 1, "a dock that goes leaves");
}

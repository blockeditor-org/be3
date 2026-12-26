use super::*;
use be_sdk_api::ChildDocks;

const OTHER_CHILD: ChildId = ChildId(11);

/// The block of `OUTER` in the root's tab 100, in its tab 101, or in both.
fn place(docks: &mut Docks, children: &[ChildId]) {
    let docked = |child: &ChildId| DockedChild {
        child: *child,
        tab: 100 + child.0 - OUTER_CHILD.0,
        block: OUTER_BLOCK,
    };
    let placed: Vec<DockedChild> = children.iter().map(docked).collect();
    docks.placed(ROOT, &placed, None);
}

fn hear(root: &mut ChildDocks, docks: &mut Docks) {
    for (_, update) in docks.take("shell") {
        root.hear(update);
    }
    docks.heard("shell", root.take_messages(ROOT));
}

/// A block's one editor changes its layout, and the user drops a tab of it, whichever of the
/// block's two tabs came first.
#[test]
fn a_block_in_two_tabs_has_its_dock_in_one_of_them() {
    let mut docks = nested();
    let mut root = ChildDocks::default();
    place(&mut docks, &[OUTER_CHILD, OTHER_CHILD]);
    hear(&mut root, &mut docks);
    assert_eq!(root.trees(OUTER_CHILD).len(), 2, "its own and its child's");
    assert!(root.trees(OTHER_CHILD).is_empty());
    assert!(root.declared(OTHER_CHILD).is_none(), "a plain child");

    // The tab with its dock closes, and the other has it.
    root.host(OUTER_CHILD, DockHold::Released);
    docks.heard("shell", root.take_messages(ROOT));
    place(&mut docks, &[OTHER_CHILD]);
    hear(&mut root, &mut docks);
    assert!(root.trees(OUTER_CHILD).is_empty());
    assert!(root.declared(OTHER_CHILD).is_some());
    place(&mut docks, &[OUTER_CHILD, OTHER_CHILD]);
    hear(&mut root, &mut docks);
    let trees = root.trees(OTHER_CHILD);
    assert_eq!(trees.len(), 2, "which stays as another opens before it");
    assert!(root.trees(OUTER_CHILD).is_empty());

    // Its editor adds a tab, then the user drops one: both have both.
    let mut owned = OwnedTree::default();
    owned.change(tree(&OUTER_TABS), Vec::new()).unwrap();
    let last = DockNodePlace::At(2);
    let three = node(
        "three",
        Some("pane"),
        last,
        DockNodeKind::Tab(DockTabHold::Locked),
    );
    let edit = edits(&mut owned, OUTER, vec![three.clone()], Vec::new());
    docks.heard("outer", vec![edit]);
    hear(&mut root, &mut docks);
    let first = DockTreeNode {
        place: DockNodePlace::At(0),
        ..three
    };
    let dropped = root.change(trees[0].joined.tree, vec![first.clone()], Vec::new());
    assert_eq!(dropped, Ok(true));
    hear(&mut root, &mut docks);
    let of = |held: &be_sdk_api::HeldTree| held.node(&own("three")).cloned();
    assert_eq!(of(&root.trees(OTHER_CHILD)[0].tree), Some(first.clone()));
    assert_eq!(of(&docks.trees[&OUTER]), Some(first));
}

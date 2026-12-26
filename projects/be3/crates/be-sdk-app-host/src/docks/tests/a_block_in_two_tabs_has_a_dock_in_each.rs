use super::*;
use be_sdk_api::ChildDocks;

const OTHER: EditorInstanceId = EditorInstanceId(5);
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

/// Each tab's editor has its own layout, which it changes and the user drops tabs in, whichever
/// opened first and though both say again and again whose they are, as each settle does.
#[test]
fn a_block_in_two_tabs_has_a_dock_in_each() {
    let mut docks = nested();
    let mut root = ChildDocks::default();
    place(&mut docks, &[OUTER_CHILD, OTHER_CHILD]);
    for _ in 0..2 {
        docks.register(OTHER, "outer", Some(of(ROOT, OTHER_CHILD)));
        docks.register(OUTER, "outer", Some(of(ROOT, OUTER_CHILD)));
        assert!(docks.docked(OUTER) && docks.docked(OTHER));
    }
    let mut owned = OwnedTree::default();
    let laid_out = edits(&mut owned, OTHER, tree(&OUTER_TABS), Vec::new());
    docks.heard("outer", vec![laid_out, declare(OTHER, Some(outer()))]);
    hear(&mut root, &mut docks);
    assert_eq!(root.trees(OUTER_CHILD).len(), 2, "its own and its child's");
    assert_eq!(root.trees(OTHER_CHILD).len(), 1);

    // The second's editor adds a tab, then the user moves that.
    let kind = DockNodeKind::Tab(DockTabHold::Locked);
    let three = node("three", Some("pane"), DockNodePlace::At(2), kind);
    let edit = edits(&mut owned, OTHER, vec![three.clone()], Vec::new());
    docks.heard("outer", vec![edit]);
    hear(&mut root, &mut docks);
    let first = DockTreeNode {
        place: DockNodePlace::At(0),
        ..three
    };
    let tree = root.trees(OTHER_CHILD)[0].joined.tree;
    let dropped = root.change(tree, vec![first.clone()], Vec::new());
    assert_eq!(dropped, Ok(true));
    hear(&mut root, &mut docks);
    let of = |held: &be_sdk_api::HeldTree| held.node(&own("three")).cloned();
    assert_eq!(of(&docks.trees[&OTHER]), Some(first.clone()));
    assert_eq!(of(&docks.trees[&OUTER]), None);
    assert_eq!(of(&root.trees(OUTER_CHILD)[0].tree), None);

    // The first tab closes: the second stays as it is.
    root.host(OUTER_CHILD, DockHold::Released);
    docks.heard("shell", root.take_messages(ROOT));
    place(&mut docks, &[OTHER_CHILD]);
    assert!(!docks.docked(OUTER));
    docks.forget(OUTER);
    hear(&mut root, &mut docks);
    assert!(docks.docked(OTHER));
    assert_eq!(of(&root.trees(OTHER_CHILD)[0].tree), Some(first));
}

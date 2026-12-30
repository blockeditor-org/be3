use super::*;

/// A tab closes before the dock joined in place of it, of the same app, is let go.
#[test]
fn a_tab_gone_before_the_dock_in_its_place_leaves_that_in_the_tree() {
    let host = TabId::new(2);
    let inner = DockSpecEntry::Group {
        key: joined_key(host),
        kind: DockGroupKind::Pinned,
        root: Box::new(DockSpecNode::Pane(pane("joined:2/inner", vec![tab(5)]))),
    };
    let main = DockSpecNode::Pane(pane("main", vec![tab(1), inner]));
    let spec = DockSpec {
        main: Some(main),
        ..DockSpec::default()
    };
    let keys = |tabs: &[u64]| -> TabKeys {
        let keys = tabs.iter().map(|tab| (TabId::new(*tab), tab.to_string()));
        keys.collect()
    };
    let (was, now) = (keys(&[1, 2, 5]), keys(&[1, 5]));
    let none = |_: &str| None;
    let mut tree = api::OwnedTree::default();
    let state = DockState::from_spec(&spec);
    let (put, gone) = own_edit(&[], &TabKeys::default(), &was, &state, true, &none, &|_| {
        None
    });
    tree.change(put, gone).expect("it is a tree");

    let held: Vec<DockTreeNode> = tree.nodes().cloned().collect();
    let state = own_state(&held, &now);
    let (put, gone) = own_edit(&held, &was, &now, &state, false, &none, &|_| None);
    tree.change(put, gone).expect("it is a tree still");
    let held: Vec<DockTreeNode> = tree.nodes().cloned().collect();
    assert_eq!(
        held.iter().filter(|node| node.id == tab_node("5")).count(),
        1
    );
    assert!(held.iter().all(|node| node.id != tab_node("2")));
}

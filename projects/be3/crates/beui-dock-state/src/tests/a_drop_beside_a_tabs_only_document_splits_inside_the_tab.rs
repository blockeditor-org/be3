use super::*;

#[test]
fn a_drop_beside_a_tabs_only_document_splits_inside_the_tab() {
    let mut state = DockState::new((1..=5).map(TabId::new));
    let leaf = state.leaves(state.main())[0];
    state.group_with_next(leaf, 3);
    let tab = |tab: u64| Entry::Tab(TabId::new(tab));
    let several = state.entries(leaf)[3];
    let within = |index: usize, side: Side| DockDrop::Within {
        leaf,
        onto: state.entries(leaf)[index],
        side,
    };

    assert!(
        !state.admits(tab(1), within(0, Side::Left)),
        "a document cannot lie beside itself"
    );
    assert!(
        !state.admits(tab(1), within(3, Side::Left)),
        "a tab of several documents is split at one of its panes"
    );
    assert!(
        !state.admits(several, within(0, Side::Left)),
        "a tab of several documents cannot lie in another tab"
    );

    state.drop_entry(tab(3), within(0, Side::Left));
    let entries = state.entries(leaf);
    assert_eq!(entries[1..], [tab(2), several]);
    let Entry::Group(group) = entries[0] else {
        panic!("the tab dropped on holds both, not {entries:?}");
    };
    let panes = state.tree_leaves(Tree::Group(group));
    let shown: Vec<_> = panes.iter().map(|pane| state.entries(*pane)).collect();
    assert_eq!(shown, vec![vec![tab(3)], vec![tab(1)]]);
    assert_eq!(state.leaves(state.main()), vec![leaf], "one pane outside");
    assert_eq!(state.focused_tab(), Some(TabId::new(3)));

    let split = DockDrop::Split {
        leaf: panes[1],
        side: Side::Right,
    };
    assert!(state.admits(tab(2), split));
    assert!(
        !state.admits(several, split),
        "nor can it be a pane of another tab"
    );
}

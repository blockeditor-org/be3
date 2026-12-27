use super::*;

/// A pane of two tabs, one of documents 1 and 2 and the other of 3 and 4.
fn two_tabs() -> (DockState, LeafId) {
    let mut state = DockState::new((1..=4).map(TabId::new));
    let leaf = state.leaves(state.main())[0];
    state.group_with_next(leaf, 0);
    state.group_with_next(leaf, 1);
    (state, leaf)
}

fn held(state: &DockState, leaf: LeafId) -> Vec<Entry> {
    state.entries(leaf)
}

#[test]
fn a_tab_never_holds_another_tab() {
    let tabs = |tabs: &[u64]| -> Vec<Entry> {
        let tabs = tabs.iter();
        tabs.map(|tab| Entry::Tab(TabId::new(*tab))).collect()
    };
    let (mut state, leaf) = two_tabs();
    let [first, second] = state.entries(leaf)[..] else {
        panic!("two tabs, not {:?}", state.entries(leaf));
    };
    state.show(TabId::new(1));

    // On the other tab, all its documents join the pane that was shown there.
    state.drop_entry(
        second,
        DockDrop::Group {
            leaf,
            onto: state.entries(leaf)[0],
        },
    );
    assert_eq!(state.entries(leaf), vec![first]);
    let inner = leaf_of(&state, 1);
    assert_eq!(held(&state, inner), tabs(&[1, 2, 3, 4]));
    assert_eq!(state.focused_leaf(), Some(inner));
    assert_eq!(
        state.active_tab(inner),
        Some(TabId::new(4)),
        "what the tab carried showed is shown"
    );

    // A document put on another inside a tab joins its row.
    let (mut state, _) = two_tabs();
    let inner = leaf_of(&state, 1);
    state.drop_tab(
        TabId::new(3),
        DockDrop::Group {
            leaf: inner,
            onto: state.entries(inner)[0],
        },
    );
    assert_eq!(held(&state, inner), tabs(&[1, 3, 2]));
    assert_eq!(state.focused_tab(), Some(TabId::new(3)));
}

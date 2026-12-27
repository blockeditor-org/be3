use super::*;

/// Documents 1 and 2 are tabs of their own, and 9 is about one of them: beside 1, then beside 2,
/// which is by then in a tab with 3, then beside 4 as that opens.
#[test]
fn a_tab_beside_a_document_opens_in_a_side_pane_of_its_tab() {
    let mut state = DockState::default();
    let about = |declared: &[u64], opens: &[(u64, DockOpensIn<TabId>)]| {
        let mut spec = spec(pane("editors", declared));
        let opens = opens.iter();
        spec.opens_in = opens.map(|(tab, at)| (TabId::new(*tab), *at)).collect();
        spec.side_panes = [(9, 1), (10, 2), (11, 4)]
            .map(|(pane, of)| (TabId::new(pane), TabId::new(of)))
            .into();
        spec
    };
    let beside = |tab, of| (tab, DockOpensIn::Beside(TabId::new(of)));
    state.reconcile(&about(&[1, 2], &[]));
    state.show(TabId::new(1));

    state.reconcile(&about(&[1, 2, 9], &[beside(9, 1)]));
    let tab = state.top_entry(TabId::new(1)).expect("it is open");
    assert_eq!(state.entry_tabs(tab), [1, 9].map(TabId::new));
    assert_ne!(leaf_of(&state, 1), leaf_of(&state, 9), "both show");
    let (alone, about_it) = (Entry::Tab(TabId::new(1)), Entry::Tab(TabId::new(9)));
    assert_eq!(state.documents(tab), [alone], "9 is no document of the tab");
    assert_eq!(state.shown_document(tab), alone, "9 has the focus");
    assert_eq!(
        state.documents(about_it),
        [about_it],
        "in a tab of its own it is"
    );
    assert_eq!(state.document_of(TabId::new(9)), TabId::new(1));
    assert_eq!(state.focused_tab(), Some(TabId::new(9)));
    let back = state.back().map(|step| step.from);
    assert_eq!(back, Some(TabId::new(1)));

    // Gone, it leaves the document a tab of its own again.
    state.show(TabId::new(2));
    let link = (3, DockOpensIn::After(TabId::new(2)));
    state.reconcile(&about(&[1, 2, 3], &[link]));
    assert_eq!(state.top_entry(TabId::new(1)), Some(alone));

    state.reconcile(&about(&[1, 2, 3, 10], &[link, beside(10, 2)]));
    let tab = state.top_entry(TabId::new(2)).expect("it is open");
    assert_eq!(tabs(&state, state.documents(tab)), [2, 3]);
    let shown = state.shown_document(tab);
    assert_eq!(shown, Entry::Tab(TabId::new(2)), "what 10 is about");
    assert_eq!(leaf_of(&state, 2), leaf_of(&state, 3));
    assert_ne!(leaf_of(&state, 2), leaf_of(&state, 10));

    // Declared together with its document, it still goes beside it, and back goes there first.
    state.reconcile(&about(&[1, 2, 3, 4, 11], &[link, beside(11, 4)]));
    let tab = state.top_entry(TabId::new(4)).expect("it is open");
    assert_eq!(state.entry_tabs(tab), [4, 11].map(TabId::new));
    let gone_back = [4, 3].map(|_| state.go_back(false).map(|step| step.from));
    assert_eq!(gone_back, [4, 3].map(|tab| Some(TabId::new(tab))));
}

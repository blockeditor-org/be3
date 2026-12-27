use super::*;

/// 2 and 3 are documents of one tab, 10 a side pane of 2, and 1 a tab of its own.
#[test]
fn a_side_pane_counts_as_its_document_for_a_swipe_and_the_switch() {
    let mut state = DockState::default();
    state.reconcile(&spec(pane("editors", &[1, 2])));
    state.show(TabId::new(2));
    let mut declared = spec(pane("editors", &[1, 2, 3, 10]));
    let after = DockOpensIn::After(TabId::new(2));
    let beside = DockOpensIn::Beside(TabId::new(2));
    declared.opens_in = [(TabId::new(3), after), (TabId::new(10), beside)].into();
    declared.side_panes = [(TabId::new(10), TabId::new(2))].into();
    state.reconcile(&declared);
    state.show(TabId::new(10));

    let (_, documents, at) = state
        .among_documents(TabId::new(10))
        .expect("it is in a tab of documents");
    assert_eq!((tabs(&state, documents), at), (vec![2, 3], 0));
    assert_eq!(
        state.document_beside(TabId::new(10), true),
        Some(TabId::new(3))
    );
    assert_eq!(state.document_beside(TabId::new(10), false), None);

    state.begin_switch(false);
    let switch = state.switch().expect("it switches");
    let mut listed = switch.tabs.clone();
    assert_eq!(listed.remove(0), TabId::new(2), "from what 10 is about");
    listed.sort();
    assert_eq!(listed, [1, 3].map(TabId::new));
}

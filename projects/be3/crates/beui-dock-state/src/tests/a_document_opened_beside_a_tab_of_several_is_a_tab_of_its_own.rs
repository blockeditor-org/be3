use super::*;

#[test]
fn a_document_opened_beside_a_tab_of_several_is_a_tab_of_its_own() {
    let mut state = DockState::default();
    let editors = |tabs: &[u64]| spec(pane("editors", tabs));
    state.reconcile(&editors(&[1, 2]));
    let leaf = leaf_of(&state, 1);
    state.group_with_next(leaf, 0);
    let tab = state.entries(leaf)[0];

    state.reconcile(&editors(&[1, 2, 3]));

    assert_eq!(
        state.entries(leaf),
        vec![tab, Entry::Tab(TabId::new(3))],
        "it lands after the tab the document declared before it is in"
    );
}

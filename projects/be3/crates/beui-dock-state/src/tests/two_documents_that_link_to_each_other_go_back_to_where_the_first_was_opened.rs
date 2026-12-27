use super::*;

#[test]
fn two_documents_that_link_to_each_other_go_back_to_where_the_first_was_opened() {
    let mut state = DockState::default();
    state.reconcile(&linked(&[9], &[]));
    state.reconcile(&linked(&[9, 1], &[]));
    state.reconcile(&linked(&[9, 1, 3], &[(3, 1)]));
    state.open(TabId::new(1));
    assert_eq!(state.focused_tab(), Some(TabId::new(1)));
    let from = state.back().map(|step| step.from);
    assert_eq!(from, Some(TabId::new(9)), "1, 3 and 1 again");
    state.go_back(true);
    assert_eq!(state.back(), None);
}

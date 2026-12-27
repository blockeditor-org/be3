use super::*;

/// Document 1 has a dock of its own, joined in its place.
#[test]
fn a_document_a_link_opens_goes_beside_one_with_a_dock_of_its_own() {
    let mut state = DockState::default();
    state.reconcile(&joined(&[]));
    let host = Entry::Group(state.hosted_by(TabId::new(1)).expect("it is joined"));
    let mut linked = joined(&[3]);
    linked.opens_in = [(TabId::new(3), DockOpensIn::After(TabId::new(1)))].into();
    state.reconcile(&linked);
    let tab = state.top_entry(TabId::new(3)).expect("it is open");
    assert_eq!(state.documents(tab), [host, Entry::Tab(TabId::new(3))]);
}

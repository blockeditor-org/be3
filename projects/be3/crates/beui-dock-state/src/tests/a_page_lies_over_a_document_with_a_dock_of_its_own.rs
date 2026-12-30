use super::*;

/// Documents 1 and 2 have docks of their own: 5 lies over the whole of 2, and what is about 2 beside
/// both.
#[test]
fn a_page_lies_over_a_document_with_a_dock_of_its_own() {
    let mut state = DockState::default();
    state.reconcile(&joined(&[]));
    state.show(TabId::new(20));
    let mut over = joined(&[5]);
    over.opens_in = [(TabId::new(5), DockOpensIn::Over(TabId::new(2)))].into();
    state.reconcile(&over);
    let page = TabId::new(5);
    assert_eq!(state.focused_tab(), Some(page));
    assert_eq!(state.pages_beneath(page), [TabId::new(20)]);
    assert!(!state.is_shown(TabId::new(20), DockMode::Tiled));
    let bar = state.standing_leaf(leaf_of(&state, 5));
    assert_eq!(state.entries(bar).len(), 2);

    let mut beside = joined(&[5, 9]);
    beside.opens_in = [(TabId::new(9), DockOpensIn::Beside(TabId::new(2)))].into();
    beside.side_panes = [(TabId::new(9), TabId::new(2))].into();
    state.reconcile(&beside);
    assert!(state.is_side_pane(TabId::new(9)));
    let [shown] = state.documents(state.tab_of(page))[..] else {
        panic!("one document and what is about it");
    };
    assert_eq!(state.shown_tab(shown), Some(page));

    state.show(page);
    let back = state.back().expect("over a page there is a way back");
    assert_eq!(back.from, TabId::new(20));
    state.go_back(true);
    assert_eq!(state.focused_tab(), Some(TabId::new(20)));
    assert_eq!(state.left_pages(), [page]);
}

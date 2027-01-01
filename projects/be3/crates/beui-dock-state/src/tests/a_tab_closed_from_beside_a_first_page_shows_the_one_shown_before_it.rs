use super::*;

#[test]
fn a_tab_closed_from_beside_a_first_page_shows_the_one_shown_before_it() {
    let mut state = DockState::default();
    let (files, first) = (TabId::new(1), TabId::new(3));
    state.reconcile(&first_page_beside(&[2], &[]));
    state.show(files);
    state.open_from(TabId::new(2), files);
    for tab in 3..=5 {
        let open: Vec<u64> = (2..=tab).collect();
        state.reconcile(&first_page_beside(&open, &[]));
        assert_eq!(state.stacked_tab(), Some(TabId::new(tab)));
        state.show(files);
    }
    let shown = |state: &DockState| state.active_tab(leaf_of(state, 3));
    state.reconcile(&first_page_beside(&[2, 3, 5], &[]));
    assert_eq!(shown(&state), Some(TabId::new(5)));
    // As one who has none of what was shown before lays it out.
    let anew = DockState::from_spec(&first_page_beside(&[2, 3], &[]));
    assert_eq!(shown(&anew), Some(TabId::new(2)));
    assert_eq!(shown(&anew.following(&state)), Some(first));
    let new = DockState::from_spec(&first_page_beside(&[6, 2, 3], &[]));
    assert_eq!(shown(&new.following(&state)), Some(TabId::new(6)));

    let mut focused = state.clone();
    focused.show(TabId::new(5));
    for state in [&mut state, &mut focused] {
        state.reconcile(&first_page_beside(&[2, 3], &[]));
        assert_eq!(shown(state), Some(first));
    }
}

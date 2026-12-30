use super::*;

#[test]
fn pages_and_where_back_goes_from_them_outlast_a_restart() {
    let mut state = paged(&[1, 2], &[(3, 2)]);
    state.show(TabId::new(1));
    state.reconcile(&laid_over(&[1, 2, 3, 4], &[(3, 2), (4, 3)]));
    let spec = state.spec();
    let mut restored = DockState::from_spec(&spec);
    restored.mark_restored();
    restored.reconcile(&laid_over(&[1, 2, 3, 4], &[(3, 2), (4, 3)]));
    assert_eq!(restored.spec(), spec);
    let shown = TabId::new(4);
    assert_eq!(restored.focused_tab(), Some(shown));
    assert_eq!(restored.pages_beneath(shown), [2, 3].map(TabId::new));
    assert_eq!(restored.back(), state.back());
    assert_eq!(restored.back().map(|back| back.from), Some(TabId::new(1)));
    let back = restored
        .back_from(shown, DockMode::Tiled)
        .map(|back| back.from);
    assert_eq!(back, Some(TabId::new(3)));

    // A tab closed comes back with those of its pages that are declared.
    let parts = state.parts();
    let part = parts.first().expect("the one with the focus").clone();
    state.reconcile(&laid_over(&[1], &[]));
    let mut again = laid_over(&[1, 2, 3], &[]);
    again.putting_back = Some(part);
    state.reconcile(&again);
    assert_eq!(state.pages_beneath(TabId::new(3)), [TabId::new(2)]);
}

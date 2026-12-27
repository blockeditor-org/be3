use super::*;

#[test]
fn back_goes_to_where_a_link_was_whatever_has_the_focus_by_then() {
    let [notes, other, source] = [1, 2, 3].map(TabId::new);
    let mut state = DockState::default();
    state.reconcile(&linked(&[1, 2], &[]));
    state.show(other);
    state.reconcile(&linked(&[1, 2, 3], &[(3, 1)]));
    let step = DockStep {
        from: notes,
        to: source,
    };
    assert_eq!(state.back(), Some(step), "it was opened by the link");

    state.go_back(false);
    state.show(other);
    state.open_from(source, notes);
    assert_eq!(state.back(), Some(step), "and is open already");
}

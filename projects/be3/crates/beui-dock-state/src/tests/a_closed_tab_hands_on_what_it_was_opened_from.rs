use super::*;

#[test]
fn a_closed_tab_hands_on_what_it_was_opened_from() {
    let [files, a, b] = [1, 2, 3].map(TabId::new);
    let mut state = DockState::default();
    for tabs in [&[1][..], &[1, 2], &[1, 2, 3]] {
        state.reconcile(&spec(pane("main", tabs)));
    }
    let kept = DockState::from_spec(&state.spec());
    assert_eq!(
        kept.back(),
        Some(DockVisit { from: a, to: b }),
        "a layout keeps what its tabs were opened from"
    );

    state.reconcile(&spec(pane("main", &[1, 3])));
    assert_eq!(state.focused_tab(), Some(b));
    assert_eq!(state.back(), Some(DockVisit { from: files, to: b }));
    state.close(files);
    assert_eq!(state.back(), None);
}

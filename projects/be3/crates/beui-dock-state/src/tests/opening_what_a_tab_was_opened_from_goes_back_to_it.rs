use super::*;

#[test]
fn opening_what_a_tab_was_opened_from_goes_back_to_it() {
    let [files, a, b, c] = [1, 2, 3, 4].map(TabId::new);
    let mut state = DockState::default();
    state.reconcile(&spec(pane("main", &[1])));
    for tabs in [&[1, 2][..], &[1, 2, 3], &[1, 2, 3, 4]] {
        state.reconcile(&spec(pane("main", tabs)));
    }
    assert_eq!(state.focused_tab(), Some(c));
    let opened = state.opens();
    let way = state.way_back(a).expect("the first document is on the way");
    assert_eq!(
        way,
        [DockVisit { from: b, to: c }, DockVisit { from: a, to: b }]
    );

    state.open(a);
    assert_eq!(state.opens(), opened, "going back opens nothing");
    assert_eq!(
        state.back(),
        Some(DockVisit { from: files, to: a }),
        "it goes back where it did"
    );
    state.open(b);
    assert_eq!(state.way_back(files).map(|way| way.len()), Some(2));
    state.open(files);
    assert_eq!(state.back(), None);
}

use super::*;

const FILES: TabId = TabId::new(1);

/// A dock laid out with its root and two documents, as a saved layout brings it back: no visit
/// says how the document shown was reached.
fn restored() -> DockState {
    let mut state = DockState::default();
    state.reconcile(&DockSpec {
        main: Some(pane("tabs", &[1, 2, 3])),
        focus: Some(TabId::new(2)),
        root: Some(FILES),
        ..DockSpec::default()
    });
    state
}

#[test]
fn back_ends_at_the_root_however_it_was_reached() {
    let mut state = restored();
    assert_eq!(state.focused_tab(), Some(TabId::new(2)));
    assert_eq!(
        state.back(),
        Some(DockVisit {
            from: FILES,
            to: TabId::new(2),
        }),
        "the root is under a document the layout opened on"
    );
    state.show(FILES);
    assert_eq!(state.back(), None, "switched to, the root is on nothing");

    state.show(TabId::new(3));
    state.show(TabId::new(2));
    state.go_back();
    assert_eq!(state.focused_tab(), Some(TabId::new(3)));
    state.go_back();
    assert_eq!(state.focused_tab(), Some(FILES));
    assert_eq!(state.back(), None);

    let mut state = restored();
    state.go_back();
    assert_eq!(state.focused_tab(), Some(FILES));
    assert_eq!(state.back(), None);
}

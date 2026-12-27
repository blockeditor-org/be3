use super::*;

#[test]
fn back_goes_to_what_opened_the_tab_and_a_switch_leaves_it() {
    let [files, a, b] = [1, 2, 3].map(TabId::new);
    let mut state = DockState::default();
    state.reconcile(&spec(pane("main", &[1])));
    assert_eq!(state.back(), None);

    state.reconcile(&spec(pane("main", &[1, 2])));
    assert_eq!(
        state.back(),
        Some(DockStep { from: files, to: a }),
        "a tab just declared is opened from the one shown"
    );
    state.show(files);
    assert_eq!(state.back(), None, "nothing opened the files");
    state.reconcile(&spec(pane("main", &[1, 2, 3])));
    let opened = state.opens();

    state.show(a);
    assert_eq!(state.back(), Some(DockStep { from: files, to: a }));
    state.show(b);
    assert_eq!(
        state.back(),
        Some(DockStep { from: files, to: b }),
        "a tab switched to keeps the back it had"
    );
    assert_eq!(state.opens(), opened);

    state.show(a);
    state.open(b);
    assert_eq!(
        state.back(),
        Some(DockStep { from: a, to: b }),
        "a link to an open tab opens it from where the link is"
    );
    state.go_back(true);
    assert_eq!(state.focused_tab(), Some(a));
    state.go_back(true);
    assert_eq!(state.focused_tab(), Some(files));
    assert_eq!(state.back(), None, "back runs out where it started");
}

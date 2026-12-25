use super::*;

#[test]
fn a_tab_closed_outside_its_area_comes_back_in_it() {
    let mut state = DockState::default();
    let open = sidebar_and_editors(&[1, 2], &[10]);
    state.reconcile(&open);
    let files = leaf_of(&state, 1);
    state.set_locked(DockLock::Area("files".to_owned()), false);
    state.drop_tab(
        TabId::new(2),
        DockDrop::Window {
            pos: Pos2::new(40.0, 40.0),
        },
    );
    state.reconcile(&open);
    assert_ne!(leaf_of(&state, 2), files, "declared again, it stays out");

    state.reconcile(&sidebar_and_editors(&[1], &[10]));
    assert!(state.windows().is_empty(), "closed, it takes its window");
    state.reconcile(&open);

    assert_eq!(leaf_of(&state, 2), files);

    // Locked in the meantime, its area still takes it back.
    state.drop_tab(
        TabId::new(2),
        DockDrop::Window {
            pos: Pos2::new(40.0, 40.0),
        },
    );
    state.set_locked(DockLock::Area("files".to_owned()), true);
    state.reconcile(&sidebar_and_editors(&[1], &[10]));
    state.reconcile(&open);

    assert_eq!(leaf_of(&state, 2), files);
}

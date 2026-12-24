use super::*;

#[test]
fn a_tab_of_an_unlocked_area_lands_where_it_is_dropped_and_is_held_where_it_locks() {
    let mut state = DockState::default();
    state.reconcile(&sidebar_and_editors(&[1, 2, 3], &[10]));
    let files = leaf_of(&state, 1);
    let editors = leaf_of(&state, 10);
    let lock = DockLock::Area("files".to_owned());
    let moved = Entry::Tab(TabId::new(1));
    let window = DockDrop::Window {
        pos: Pos2::new(40.0, 40.0),
    };
    let into = |leaf, index| DockDrop::Tab { leaf, index };

    state.set_locked(lock.clone(), false);
    assert!(!state.is_tab_locked(TabId::new(1)));
    assert!(
        !state.admits(moved, into(editors, usize::MAX)),
        "another area that is locked takes no tab"
    );
    state.drop_entry(moved, window);
    assert_eq!(state.windows().len(), 1, "a free tab floats");

    state.set_locked(lock.clone(), true);
    assert!(state.is_tab_locked(TabId::new(2)));
    assert!(
        !state.is_tab_locked(TabId::new(1)),
        "a tab out of the area is free once it locks again"
    );
    assert!(
        !state.admits(moved, into(files, 0)),
        "and stays out of it while it is locked"
    );

    state.set_locked(lock.clone(), false);
    state.drop_entry(moved, into(files, 1));
    assert_eq!(
        state.entries(files),
        [2, 1, 3].map(|tab| Entry::Tab(TabId::new(tab))),
        "it goes in where it is dropped"
    );
    state.set_locked(lock, true);
    assert!(
        !state.admits(moved, window),
        "where it is held once the area locks"
    );
}

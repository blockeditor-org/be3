use super::*;

#[test]
fn the_tabs_keys_and_a_tabs_own_documents_open_nothing() {
    let [files, a, b] = [1, 2, 3].map(TabId::new);
    let mut state = DockState::default();
    for tabs in [&[1][..], &[1, 2], &[1, 2, 3]] {
        state.reconcile(&spec(pane("main", tabs)));
    }
    let opened = state.opens();
    assert_eq!(opened, 2);

    state.walk_tabs(false);
    assert_eq!(state.focused_tab(), Some(a));
    state.end_walk();
    assert_eq!(state.opens(), opened);
    assert_eq!(state.back(), Some(DockStep { from: files, to: a }));

    let leaf = leaf_of(&state, 2);
    let index = state.find(b).expect("it is open").index;
    state.drop_tab(
        a,
        DockDrop::Group {
            leaf,
            onto: state.entries(leaf)[index],
        },
    );
    assert_eq!(
        state.top_entry(a),
        state.top_entry(b),
        "two documents of one tab are one page"
    );
    assert_ne!(state.top_entry(a), state.top_entry(files));
}

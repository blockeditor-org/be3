use super::*;

#[test]
fn only_the_focused_pane_of_several_has_the_accent_line() {
    let tab = TabId::new;
    let mut state = DockState::new([tab(1), tab(2)]);
    let left = state.leaves(state.main())[0];
    state.drop_entry(
        Entry::Tab(tab(2)),
        DockDrop::Split {
            leaf: left,
            side: Side::Right,
        },
    );
    let right = state.find(tab(2)).expect("in the dock").leaf;
    state.focus(right);
    assert!(lines_focus(&state, right));
    assert!(!lines_focus(&state, left));

    let floating = Rect::from_min_size(Pos2::new(100.0, 80.0), FLOATING_SIZE);
    state.open_window(floating, vec![tab(3), tab(4)]);
    let window = state.find(tab(3)).expect("in the window").leaf;
    state.focus(window);
    assert!(
        !lines_focus(&state, window),
        "the outline of a window of one pane says it is focused"
    );
    assert!(!lines_focus(&state, right));

    state.drop_entry(
        Entry::Tab(tab(4)),
        DockDrop::Split {
            leaf: window,
            side: Side::Right,
        },
    );
    let beside = state.find(tab(4)).expect("in the window").leaf;
    state.focus(beside);
    assert!(lines_focus(&state, beside));
    assert!(!lines_focus(&state, window));
}

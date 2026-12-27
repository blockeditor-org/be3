use super::*;

#[test]
fn a_panes_page_lies_along_the_edges_of_its_window_that_nothing_is_between() {
    let tab = TabId::new;
    let mut state = DockState::new([tab(1)]);
    let floating = Rect::from_min_size(Pos2::new(100.0, 80.0), FLOATING_SIZE);
    state.open_window(floating, vec![tab(2), tab(3), tab(4)]);
    let window = state.find(tab(2)).expect("in the window").leaf;
    let all = InsetSides::ALL;
    assert_eq!(pane_edges(&state, window), all);
    assert_eq!(body_edges(&state, window), all.top(false), "below its tabs");
    state.set_vertical(window, true);
    assert_eq!(body_edges(&state, window), all.left(false), "beside them");
    state.set_vertical(window, false);

    let split = |state: &mut DockState, moved: u64, leaf: LeafId, side: Side| {
        state.drop_entry(Entry::Tab(tab(moved)), DockDrop::Split { leaf, side });
        state.find(tab(moved)).expect("in the window").leaf
    };
    let right = split(&mut state, 3, window, Side::Right);
    let below = split(&mut state, 4, right, Side::Below);
    let titled = all.top(false);
    assert_eq!(
        pane_edges(&state, window),
        titled.right(false),
        "a window of several panes has its title bar over them"
    );
    assert_eq!(pane_edges(&state, right), titled.left(false).bottom(false));
    assert_eq!(pane_edges(&state, below), titled.left(false));
}

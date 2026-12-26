use super::*;

/// Walking past a tab of several documents and past another pane's leaves the visits as they were
/// but for the tab the walk ends on.
#[test]
fn tabs_passed_over_do_not_count_as_shown() {
    let recent = |state: &DockState| -> Vec<u64> {
        let recent = state.recent_tabs();
        recent.iter().map(|tab| tab.value()).collect()
    };
    let (mut state, leaf) = walked();
    let beside = state.active_entry(leaf).expect("the pane shows a tab");
    let side = Side::Right;
    state.drop_entry(beside, DockDrop::Split { leaf, side });
    assert_eq!(recent(&state), [4, 1, 3, 2]);
    let visited = state.history.clone();

    state.show(TabId::new(3));
    state.show(TabId::new(4));
    state.show(TabId::new(1));
    assert_eq!(recent(&state), [1, 4, 3, 2]);
    let before = state.history.clone();
    assert_ne!(before, visited);
    // Past 4, in the other pane, and the tab of 2 and 3, back to 1.
    for shown in [4, 3, 1] {
        state.walk_tabs(false);
        assert_eq!(state.focused_tab(), Some(TabId::new(shown)));
    }
    assert_eq!(recent(&state), [1, 4, 3, 2]);
    assert_eq!(state.history, before);
    state.walk_tabs(true);
    state.end_walk();
    assert_eq!(recent(&state), [3, 1, 4, 2], "4 was only passed over");
}

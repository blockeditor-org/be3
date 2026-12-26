use super::*;

/// A tab shown another way before the walk ends is where the next press walks from.
#[test]
fn a_tab_shown_another_way_starts_a_new_walk() {
    let (mut state, _) = walked();
    state.walk_tabs(false);
    assert_eq!(state.focused_tab(), Some(TabId::new(1)));
    state.show(TabId::new(3));
    state.walk_tabs(false);
    assert_eq!(state.focused_tab(), Some(TabId::new(1)), "the one before 3");
    let recent: Vec<u64> = state.recent_tabs().iter().map(|tab| tab.value()).collect();
    assert_eq!(recent, [1, 3, 4, 2], "3 was shown, not passed over");
}

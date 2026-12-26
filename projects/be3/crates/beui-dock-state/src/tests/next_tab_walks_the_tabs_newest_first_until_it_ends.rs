use super::*;

#[test]
fn next_tab_walks_the_tabs_newest_first_until_it_ends() {
    let shown = |state: &DockState| state.focused_tab().expect("a tab is shown").value();
    let (mut state, _) = walked();

    state.walk_tabs(false);
    assert_eq!(shown(&state), 1, "the tab shown before");
    state.walk_tabs(false);
    assert_eq!(shown(&state), 3, "the document its tab showed last");
    state.end_walk();
    let recent: Vec<u64> = state.recent_tabs().iter().map(|tab| tab.value()).collect();
    assert_eq!(recent, [3, 4, 1, 2], "1 was only passed over");

    state.walk_tabs(false);
    state.end_walk();
    assert_eq!(shown(&state), 4, "and back to the one it left");
    state.walk_tabs(true);
    assert_eq!(shown(&state), 1, "backwards, the one shown longest ago");
}

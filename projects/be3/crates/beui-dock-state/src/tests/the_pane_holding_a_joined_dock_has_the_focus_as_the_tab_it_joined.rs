use super::*;
use crate::joined_key;

/// The pane whose tab a dock joined has no tab of its own to show: pressing its bar focuses the
/// tab that hosts the dock.
#[test]
fn the_pane_holding_a_joined_dock_has_the_focus_as_the_tab_it_joined() {
    let hosting = TabId::new(2);
    let mut state = DockState::default();
    state.reconcile(&spec(pane("editors", &[2])));
    let holder = state.leaves(state.main())[0];
    state.host_group(
        hosting,
        &joined_key(hosting),
        &pane("joined:2/text", &[10]),
        None,
    );
    state.focus(holder);
    assert_eq!(state.focused_tab(), None);
    assert_eq!(state.focused_or_host(), Some(hosting));
}

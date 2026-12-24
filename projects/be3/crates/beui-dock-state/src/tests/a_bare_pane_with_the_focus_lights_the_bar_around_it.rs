use super::*;
use crate::joined_key;

#[test]
fn a_bare_pane_with_the_focus_lights_the_bar_around_it() {
    let hosting = TabId::new(2);
    let focused_bar = |bare| {
        let mut state = DockState::default();
        state.reconcile(&spec(pane("editors", &[2])));
        let holder = state.leaves(state.main())[0];
        let mut joined = pane("joined:2/text", &[10]);
        if let DockSpecNode::Pane(joined) = &mut joined {
            joined.bare = bare;
        }
        state.host_group(hosting, &joined_key(hosting), &joined, None);
        state.focus(leaf_of(&state, 10));
        state.focused_bar() == Some(holder)
    };
    assert!(focused_bar(true));
    assert!(!focused_bar(false), "its own bar");
}

use super::*;
use crate::dock::{Entry, TabId};
use crate::dock_host::unstyled::DockApi;

const MOVE: Modifiers = Modifiers {
    ctrl: true,
    shift: true,
    ..Modifiers::NONE
};

#[test]
fn ctrl_shift_and_an_arrow_move_the_focused_dock_tab_along_its_bar() {
    let _root = crate::reactive::RootScope::new();
    let (document, dock) = dock_of(3);
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.frame(Vec::new());
    let first = dock_tab_extent(&harness, dock, "Tab 1", 1);
    harness.click(harness.center(dock_tab(harness.document(), dock, "Tab 1")));
    harness.frame(Vec::new());
    harness.key(Key::ArrowRight, MOVE);
    harness.frames_to_settle();
    assert_eq!(
        dock_tab_extent(&harness, dock, "Tab 1", 1),
        first,
        "with the focus on nothing, nothing moves"
    );

    focus_dock_tab(&mut harness, "dock.tab.1");
    harness.key(Key::ArrowRight, MOVE);
    harness.frames_to_settle();

    let state = harness.document().api::<DockApi>(dock).state();
    let leaf = state.leaves(state.main())[0];
    assert_eq!(
        state.entries(leaf),
        [2, 1, 3].map(|id| Entry::Tab(TabId::new(id))).to_vec(),
        "ctrl, shift and the right arrow move the focused tab one place along"
    );
    assert_eq!(
        dock_tab_extent(&harness, dock, "Tab 2", 2).left(),
        first.left(),
        "the tab it passed glides into its old place"
    );

    harness.key(Key::ArrowLeft, MOVE);
    harness.frames_to_settle();
    let state = harness.document().api::<DockApi>(dock).state();
    assert_eq!(
        state.entries(leaf),
        [1, 2, 3].map(|id| Entry::Tab(TabId::new(id))).to_vec(),
        "ctrl, shift and the left arrow move it back, keeping the focus on it"
    );
}

use super::*;
use crate::dock::TabId;
use crate::dock_host::unstyled::DockApi;

/// Ctrl+W closes the tab shown, and pressed again the one shown then.
#[test]
fn ctrl_w_closes_the_tab_shown() {
    let _root = crate::reactive::RootScope::new();
    let (document, dock) = dock_of(3);
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.frame(Vec::new());
    let open = |harness: &Harness| harness.document().api::<DockApi>(dock).state().all_tabs();
    let tab = harness.center(dock_tab(harness.document(), dock, "Tab 2"));
    harness.click(tab);
    harness.frame(Vec::new());

    harness.key(Key::W, Modifiers::CTRL);
    harness.frame(Vec::new());
    let left = open(&harness);
    assert_eq!(left, [TabId::new(1), TabId::new(3)]);
    harness.key(Key::W, Modifiers::CTRL);
    harness.frame(Vec::new());
    assert_eq!(open(&harness).len(), 1);
}

use super::*;
use crate::joined_key;

fn joined(host: u64, root: DockSpecNode) -> DockSpecEntry {
    DockSpecEntry::Group {
        key: joined_key(TabId::new(host)),
        kind: DockGroupKind::Pinned,
        root: Box::new(root),
    }
}

fn bare(id: &str, entry: DockSpecEntry) -> DockSpecNode {
    let mut pane = pane_spec(id);
    pane.bare = true;
    pane.entries = vec![entry];
    DockSpecNode::Pane(pane)
}

/// The tabs whose menus the bar of the outermost pane shows, with `entry` in it.
fn menus(entry: DockSpecEntry) -> Vec<TabId> {
    let mut pane = pane_spec("windows");
    pane.entries = vec![entry];
    let mut state = DockState::default();
    state.reconcile(&spec(DockSpecNode::Pane(pane)));
    let leaf = state.leaves(state.main())[0];
    state.menu_tabs(leaf)
}

#[test]
fn a_joined_tabs_bar_shows_the_menus_of_every_tab_hosting_it() {
    let tab = |tab| DockSpecEntry::Tab(TabId::new(tab));
    let editor = joined(2, bare("canvas", tab(3)));
    assert_eq!(
        menus(joined(1, bare("session", editor))),
        [3, 2, 1].map(TabId::new),
        "two docks deep, innermost first"
    );

    let mut panels = pane_spec("panels");
    panels.entries = vec![tab(3), tab(4)];
    assert_eq!(
        menus(joined(1, DockSpecNode::Pane(panels))),
        [TabId::new(1)],
        "a dock with tabs of its own shows its host's menu on the host's own"
    );
    assert_eq!(menus(tab(5)), [TabId::new(5)]);
}

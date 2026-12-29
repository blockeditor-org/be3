use super::*;
use crate::joined_key;

const TOP: DockBarPlacement = DockBarPlacement::Over(DockEdge::Top, DockAlign::Center);

fn tabs(ids: &[u64]) -> Vec<TabId> {
    ids.iter().map(|id| TabId::new(*id)).collect()
}

#[test]
fn a_hosting_tabs_bars_are_around_the_whole_dock_joined_in_its_place() {
    let mut state = DockState::default();
    state.reconcile(&spec(pane("main", &[1, 2])));
    state.show(TabId::new(2));
    state.add_bar(TabId::new(20), Some(TabId::new(2)), TOP);
    state
        .host_group(
            TabId::new(2),
            &joined_key(TabId::new(2)),
            &split(
                "joined:2/split",
                Direction::Horizontal,
                0.5,
                pane("joined:2/left", &[10]),
                pane("joined:2/right", &[11, 12]),
            ),
            Some(TabId::new(10)),
        )
        .expect("the hosted dock declares tabs");
    state
        .host_group(
            TabId::new(11),
            &joined_key(TabId::new(11)),
            &pane("joined:11/main", &[30]),
            Some(TabId::new(30)),
        )
        .expect("the dock hosted in it declares tabs");
    state.show(TabId::new(30));
    let tree = |tab: u64| {
        let leaf = state.find(TabId::new(tab)).expect("the tab is held").leaf;
        state.tree_of(leaf).expect("its pane is in a tree")
    };
    assert_eq!(state.hosts_of(tree(1)), tabs(&[]));
    assert_eq!(state.hosts_of(tree(10)), tabs(&[2]));
    assert_eq!(state.hosts_of(tree(30)), tabs(&[2, 11]));

    let shown = |state: &DockState, tab: u64| {
        let mut state = state.clone();
        state.show(TabId::new(tab));
        [2, 11].map(|host| state.is_page_shown(TabId::new(host), DockMode::Tiled))
    };
    assert_eq!(shown(&state, 30), [true, true]);
    assert_eq!(
        shown(&state, 12),
        [true, false],
        "a tab beside the dock joined deepest covers it alone"
    );
    assert_eq!(shown(&state, 1), [false, false]);
    assert!(state.is_bar_shown(TabId::new(20), DockMode::Tiled));
    state.close(TabId::new(10));
    assert!(
        state.is_bar_shown(TabId::new(20), DockMode::Tiled),
        "whichever of the dock's panes are left"
    );
}

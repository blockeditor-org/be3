use super::*;

#[test]
fn next_tab_walks_the_panes_split_beside_but_not_another_area() {
    let mut state = DockState::default();
    state.reconcile(&sidebar_and_editors(&[1], &[10, 11, 12]));
    let editors = leaf_of(&state, 10);
    state.drop_tab(
        TabId::new(12),
        DockDrop::Split {
            leaf: editors,
            side: Side::Right,
        },
    );
    let tabs = state.neighbouring_tabs();
    assert_eq!(tabs.len(), 3, "{tabs:?}");
    assert_eq!(tabs[0], Entry::Tab(TabId::new(12)), "from the one shown");
    assert!(!tabs.contains(&Entry::Tab(TabId::new(1))), "not the files");
}

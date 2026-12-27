use super::*;

#[test]
fn a_pane_dropped_beside_a_tabs_only_document_goes_into_the_tab() {
    let mut state = DockState::from_spec(&spec(split(
        "root",
        Direction::Horizontal,
        0.5,
        pane("left", &[1]),
        pane("right", &[2, 3]),
    )));
    let (onto, carried) = (leaf_of(&state, 1), leaf_of(&state, 2));
    let drop = DockDrop::Within {
        leaf: onto,
        onto: state.entries(onto)[0],
        side: Side::Below,
    };
    assert!(state.admits_leaf(carried, drop));
    state.drop_leaf(carried, drop);
    assert_eq!(state.leaves(state.main()), vec![onto]);
    let [Entry::Group(group)] = state.entries(onto)[..] else {
        panic!("one tab, not {:?}", state.entries(onto));
    };
    let panes = state.tree_leaves(Tree::Group(group));
    let held: Vec<_> = panes.iter().map(|pane| state.entries(*pane)).collect();
    let tabs = |tabs: &[u64]| {
        tabs.iter()
            .map(|tab| Entry::Tab(TabId::new(*tab)))
            .collect::<Vec<_>>()
    };
    assert_eq!(held, vec![tabs(&[1]), tabs(&[2, 3])]);
}

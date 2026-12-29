use super::*;

fn shown(state: &DockState) -> Vec<u64> {
    let tabs = state.stacked_tabs().into_iter();
    tabs.map(TabId::value).collect()
}

/// Documents 1 to 5 are tabs of their own, of which 1 is shown.
#[test]
fn a_document_put_on_a_half_shows_together_with_the_one_shown() {
    let mut state = DockState::new((1..=5).map(TabId::new));
    let tab = |tab: u64| Entry::Tab(TabId::new(tab));
    let half = |side: Side| DockDrop::Half { side };
    let mode = DockMode::Stacked;
    state.show(TabId::new(1));
    assert!(
        !state.admits(tab(1), half(Side::Below)),
        "nor beside itself"
    );

    state.drop_entry(tab(2), half(Side::Below));
    assert_eq!(shown(&state), [1, 2]);
    assert!(
        [1, 2]
            .iter()
            .all(|tab| state.is_shown(TabId::new(*tab), mode))
    );
    assert!(!state.is_shown(TabId::new(3), mode));
    let halves = state.halves().expect("two are shown");
    let group = state.document_group_of(halves.first).expect("in one tab");
    assert_eq!(
        state.tree_leaves(Tree::Group(group)),
        [halves.first, halves.second],
        "the layout has the same split"
    );

    state.drop_entry(tab(3), half(Side::Above));
    assert_eq!(shown(&state), [3, 2]);
    assert_eq!(
        state.entries(halves.first),
        [tab(1), tab(3)],
        "the one it took the place of stays beside it"
    );

    state.drop_entry(tab(2), half(Side::Above));
    assert_eq!(shown(&state), [2, 3], "the halves change places");
}

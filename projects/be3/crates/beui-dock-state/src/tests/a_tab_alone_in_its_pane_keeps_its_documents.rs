use super::*;

#[test]
fn a_tab_alone_in_its_pane_keeps_its_documents() {
    let mut state = DockState::new((1..=3).map(TabId::new));
    let leaf = state.leaves(state.main())[0];
    state.group_with_next(leaf, 1);
    let group = state.document_group_of(leaf_of(&state, 2)).unwrap();

    state.remove(TabId::new(1));

    assert_eq!(state.entries(leaf), vec![Entry::Group(group)]);
    assert_eq!(
        state.documents(Entry::Group(group)),
        [2, 3].map(|tab| Entry::Tab(TabId::new(tab))),
        "the only tab of a pane holds several documents"
    );
    state.drop_tab(
        TabId::new(3),
        DockDrop::Split {
            leaf: leaf_of(&state, 2),
            side: Side::Right,
        },
    );
    assert_eq!(
        state.leaves(state.main()),
        vec![leaf],
        "split, they are still in the tab"
    );
    let read = DockState::from_spec(&state.spec());
    assert_eq!(read.spec(), state.spec(), "a saved tab comes back whole");

    state.remove(TabId::new(3));
    assert_eq!(
        state.entries(leaf),
        vec![Entry::Tab(TabId::new(2))],
        "with one document left the tab is that document"
    );
}

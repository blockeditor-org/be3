use super::*;

#[test]
fn a_pinned_group_keeps_its_last_tab_and_survives_being_emptied() {
    let (mut state, leaf, group) = beside_a_pinned_group(&[10, 11]);

    state.remove(TabId::new(11));

    assert_eq!(
        state.entries(leaf),
        vec![Entry::Tab(TabId::new(1)), Entry::Group(group)],
        "a pinned group with one tab stays a group"
    );

    state.remove(TabId::new(10));

    assert!(state.is_pinned(group), "an emptied pinned group is kept");
    assert!(state.group_tabs(group).is_empty());

    state.remove(TabId::new(1));

    assert_eq!(
        state.entries(leaf),
        vec![Entry::Group(group)],
        "a pane holding only a pinned group keeps the group"
    );
}

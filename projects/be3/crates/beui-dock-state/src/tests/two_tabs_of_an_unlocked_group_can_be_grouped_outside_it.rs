use super::*;

#[test]
fn two_tabs_of_an_unlocked_group_can_be_grouped_outside_it() {
    let (mut state, leaf, group) = beside_a_pinned_group(&[10, 11, 12]);
    state.set_locked(DockLock::Group("nested".to_owned()), false);
    for tab in [10, 11] {
        state.drop_tab(TabId::new(tab), DockDrop::Tab { leaf, index: 0 });
    }
    assert_eq!(state.group_tabs(group), vec![TabId::new(12)]);
    let onto = state
        .entries(leaf)
        .iter()
        .position(|entry| *entry == Entry::Tab(TabId::new(11)))
        .expect("the unlocked tab sits outside the group");
    let target = DockDrop::Group {
        leaf,
        onto: state.entries(leaf)[onto],
    };

    assert!(state.admits(Entry::Tab(TabId::new(10)), target));
    state.drop_tab(TabId::new(10), target);

    let Some(Entry::Group(made)) = state
        .entries(leaf)
        .iter()
        .copied()
        .find(|entry| matches!(entry, Entry::Group(made) if *made != group))
    else {
        panic!("the two tabs make a group, not {:?}", state.entries(leaf));
    };
    assert_eq!(state.group_tabs(made), vec![TabId::new(11), TabId::new(10)]);
    assert_eq!(state.group_tabs(group), vec![TabId::new(12)]);
}

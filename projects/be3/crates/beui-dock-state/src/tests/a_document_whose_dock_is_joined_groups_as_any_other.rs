use super::*;

#[test]
fn a_document_whose_dock_is_joined_groups_as_any_other() {
    let (mut state, leaf, group) = beside_a_pinned_group(&[10]);
    let at = (state.entries(leaf).iter()).position(|entry| *entry == Entry::Group(group));
    let onto = DockDrop::Group {
        leaf,
        onto: state.entries(leaf)[at.unwrap()],
    };

    assert!(state.admits(Entry::Tab(TabId::new(1)), onto));
    state.drop_tab(TabId::new(1), onto);

    let [tab] = state.entries(leaf)[..] else {
        panic!("one tab, not {:?}", state.entries(leaf));
    };
    assert_eq!(
        state.documents(tab),
        vec![Entry::Group(group), Entry::Tab(TabId::new(1))],
        "the document and its panes are one of the two in the tab"
    );
    assert_eq!(state.group_tabs(group), vec![TabId::new(10)]);
}

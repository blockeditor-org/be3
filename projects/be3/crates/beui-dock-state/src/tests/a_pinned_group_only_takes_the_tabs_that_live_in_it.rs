use super::*;

#[test]
fn a_pinned_group_only_takes_the_tabs_that_live_in_it() {
    let (mut state, _, group) = beside_a_pinned_group(&[10]);
    let inner = state.tree_leaves(Tree::Group(group))[0];

    state.drop_tab(
        TabId::new(1),
        DockDrop::Tab {
            leaf: inner,
            index: 1,
        },
    );

    assert_eq!(
        state.group_tabs(group),
        vec![TabId::new(10)],
        "a tab from outside is refused"
    );
    state.set_locked(DockLock::Group("nested".to_owned()), false);
    state.drop_tab(
        TabId::new(1),
        DockDrop::Tab {
            leaf: inner,
            index: usize::MAX,
        },
    );
    assert_eq!(
        state.group_tabs(group),
        vec![TabId::new(10)],
        "unlocked too: a pinned group holds only its own tabs"
    );

    state.drop_tab(
        TabId::new(10),
        DockDrop::Window {
            pos: Pos2::new(40.0, 40.0),
        },
    );

    assert!(
        state.group_tabs(group).is_empty(),
        "its own tab can leave once the group is unlocked"
    );
    assert_eq!(state.windows().len(), 1);

    let inner = state.tree_leaves(Tree::Group(group))[0];
    state.drop_tab(
        TabId::new(10),
        DockDrop::Tab {
            leaf: inner,
            index: 0,
        },
    );

    assert_eq!(
        state.group_tabs(group),
        vec![TabId::new(10)],
        "and its own tab can come back"
    );
    assert!(state.windows().is_empty());
}

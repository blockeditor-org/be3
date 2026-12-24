use super::*;

#[test]
fn a_locked_groups_tabs_stay_in_it_until_it_is_unlocked() {
    let (mut state, leaf, group) = beside_a_pinned_group(&[10, 11]);
    let lock = DockLock::Group("nested".to_owned());
    let window = DockDrop::Window {
        pos: Pos2::new(40.0, 40.0),
    };
    let outside = DockDrop::Tab { leaf, index: 0 };

    assert!(state.is_locked(&lock));
    assert!(state.is_tab_locked(TabId::new(10)));
    assert!(!state.admits(Entry::Tab(TabId::new(10)), window));
    assert!(!state.admits(Entry::Tab(TabId::new(10)), outside));
    let inner = state.tree_leaves(Tree::Group(group))[0];
    assert!(
        !state.admits_leaf(inner, window),
        "the pane holding locked tabs cannot be dragged out either"
    );
    state.drop_tab(TabId::new(10), window);
    assert_eq!(
        state.group_tabs(group),
        vec![TabId::new(10), TabId::new(11)]
    );

    state.set_locked(lock.clone(), false);
    assert!(
        !state.is_tab_locked(TabId::new(11)),
        "unlocking frees every tab"
    );
    state.drop_tab(TabId::new(10), window);
    assert_eq!(state.group_tabs(group), vec![TabId::new(11)]);

    state.set_locked(lock.clone(), true);
    assert!(
        state.is_tab_locked(TabId::new(11)),
        "locking holds the tabs in the group"
    );
    assert!(
        !state.is_tab_locked(TabId::new(10)),
        "and leaves the tab that is away free"
    );
    assert!(state.admits(Entry::Tab(TabId::new(10)), outside));

    let inner = state.tree_leaves(Tree::Group(group))[0];
    let back = DockDrop::Tab {
        leaf: inner,
        index: usize::MAX,
    };
    assert!(
        !state.admits(Entry::Tab(TabId::new(10)), back),
        "a locked group takes nothing in, its own tab neither"
    );
    state.set_locked(lock.clone(), false);
    state.drop_tab(TabId::new(10), back);
    state.set_locked(lock, true);
    assert!(
        state.is_tab_locked(TabId::new(10)),
        "back inside, it is locked again"
    );
    assert_eq!(
        state.group_tabs(group),
        vec![TabId::new(11), TabId::new(10)]
    );
}

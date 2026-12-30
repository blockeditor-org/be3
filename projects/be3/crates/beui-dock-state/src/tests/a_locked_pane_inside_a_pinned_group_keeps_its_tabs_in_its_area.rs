use super::*;

#[test]
fn a_locked_pane_inside_a_pinned_group_keeps_its_tabs_in_its_area() {
    let mut state = DockState::default();
    let inner = split(
        "inner",
        Direction::Horizontal,
        0.5,
        locked("locked", &[10]),
        pane("free", &[11]),
    );
    let main = DockSpecNode::Pane(DockSpecPane {
        entries: vec![
            DockSpecEntry::Tab(TabId::new(1)),
            DockSpecEntry::Group {
                key: "nested".to_owned(),
                kind: DockGroupKind::Pinned,
                root: Box::new(inner),
            },
        ],
        ..pane_spec("main")
    });
    state.reconcile(&spec(main));
    let lock = |state: &DockState, tab| state.lock_of(leaf_of(state, tab));
    let area = DockLock::Area("locked".to_owned());
    let group = DockLock::Group("nested".to_owned());
    assert_eq!(
        lock(&state, 10),
        Some(area.clone()),
        "a tab in a locked pane is held by that area, inside the group too"
    );
    assert_eq!(lock(&state, 11), Some(group.clone()));

    let free = leaf_of(&state, 11);
    state.drop_tab(
        TabId::new(10),
        DockDrop::Tab {
            leaf: free,
            index: usize::MAX,
        },
    );
    assert_ne!(
        leaf_of(&state, 10),
        free,
        "the locked tab stays in its area"
    );

    let main = leaf_of(&state, 1);
    state.set_locked(area, false);
    state.drop_tab(
        TabId::new(10),
        DockDrop::Tab {
            leaf: main,
            index: usize::MAX,
        },
    );
    assert_eq!(leaf_of(&state, 10), main, "unlocked, it leaves the group");

    state.set_locked(group, false);
    let free = leaf_of(&state, 11);
    state.drop_tab(
        TabId::new(10),
        DockDrop::Tab {
            leaf: free,
            index: usize::MAX,
        },
    );
    assert_eq!(
        leaf_of(&state, 10),
        free,
        "and the group takes it back once it is unlocked, as a tab declared in it"
    );
}

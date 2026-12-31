use super::*;

#[test]
fn nothing_is_dropped_beside_the_panes_where_a_first_page_stands() {
    let mut state = DockState::default();
    state.reconcile(&first_page_beside(&[2, 3], &[]));
    let (beside, editors) = (leaf_of(&state, 1), leaf_of(&state, 3));
    assert_eq!(
        state.first_page_pane(Tree::Surface(state.main())),
        Some(beside)
    );
    let document = Entry::Tab(TabId::new(3));
    let onto = Entry::Tab(TabId::new(1));
    let side = Side::Below;
    for target in [
        DockDrop::Tab {
            leaf: beside,
            index: 0,
        },
        DockDrop::Group { leaf: beside, onto },
        DockDrop::Within {
            leaf: beside,
            onto,
            side,
        },
        DockDrop::Split { leaf: beside, side },
    ] {
        assert!(!state.admits(document, target), "{target:?}");
    }
    let split = DockDrop::Split {
        leaf: editors,
        side,
    };
    assert!(state.admits(Entry::Tab(TabId::new(2)), split));

    let opening = DockDrop::Tab {
        leaf: editors,
        index: 1,
    };
    assert!(
        state.admits(Entry::Tab(TabId::new(9)), opening),
        "one yet to open goes among the tabs"
    );

    let mut kept = DockState::from_spec(&state.spec());
    let main = Tree::Surface(kept.main());
    assert_eq!(kept.first_page_pane(main), Some(leaf_of(&kept, 1)));

    kept.set_locked(DockLock::Area("editors".to_owned()), false);
    for tab in [2, 3] {
        let pos = Pos2::new(40.0, 40.0);
        kept.drop_tab(TabId::new(tab), DockDrop::Window { pos });
    }
    let left = kept.tree_leaves(main).into_iter();
    let left: Vec<_> = left.map(|leaf| kept.pane_key(leaf)).collect();
    assert_eq!(
        left,
        [Some("files"), Some("editors")],
        "the pane it stands beside stays while its tabs are elsewhere"
    );
}

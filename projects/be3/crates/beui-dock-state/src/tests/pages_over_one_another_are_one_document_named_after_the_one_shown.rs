use super::*;

/// The files (2) beside a chat (1), a folder (3) over them and one in it (4) over that.
#[test]
fn pages_over_one_another_are_one_document_named_after_the_one_shown() {
    let mut state = paged(&[1, 2], &[(3, 2), (4, 3)]);
    let leaf = leaf_of(&state, 1);
    let [_, pages] = state.entries(leaf)[..] else {
        panic!("two tabs: {:?}", state.entries(leaf));
    };
    assert_eq!(state.standing_tabs(pages), [TabId::new(4)]);
    assert_eq!(state.shown_tab(pages), Some(TabId::new(4)));
    assert_eq!(state.documents(pages), [pages], "one document, not three");
    for page in [2, 3, 4] {
        assert_eq!(state.tab_of(TabId::new(page)), pages);
    }
    let shown = state.shown_tabs(DockMode::Tiled);
    assert_eq!(shown, [4].map(TabId::new));
    assert_eq!(
        state.pages_beneath(TabId::new(4)),
        [2, 3].map(TabId::new),
        "from the first"
    );
    let mut back = state.clone();
    back.uncover(TabId::new(4));
    for (state, pages, left) in [
        (&state, vec![2, 3, 4], vec![]),
        (&back, vec![2, 3], vec![4]),
    ] {
        let ids = |tabs: Vec<TabId>| tabs.into_iter().map(TabId::value).collect::<Vec<_>>();
        for page in [2, 3] {
            assert_eq!(ids(state.pages_with(TabId::new(page))), pages);
            assert_eq!(ids(state.left_over(TabId::new(page))), left);
        }
        assert_eq!(state.pages_with(TabId::new(1)), [TabId::new(1)]);
    }

    state.begin_switch(false);
    let switch = state.switch().expect("two to switch between");
    assert_eq!(
        switch.tabs,
        [4, 1].map(TabId::new),
        "none beneath is listed"
    );
    state.cancel_switch();

    // It moves and is grouped as one tab.
    state.group_with_next(leaf, 0);
    let tab = state.tab_of(TabId::new(4));
    assert_eq!(state.documents(tab), [Entry::Tab(TabId::new(1)), pages]);
    assert_eq!(state.documents_of(Entry::Tab(TabId::new(4))).at, 1);
    let inside = leaf_of(&state, 1);
    state.drop_entry(
        pages,
        DockDrop::Split {
            leaf: inside,
            side: Side::Right,
        },
    );
    assert_eq!(state.tab_of(TabId::new(4)), tab, "beside it in one tab");
    assert!(state.is_shown(TabId::new(1), DockMode::Tiled));
    assert!(state.is_shown(TabId::new(4), DockMode::Tiled));
    assert_eq!(state.pages_beneath(TabId::new(4)), [2, 3].map(TabId::new));
}

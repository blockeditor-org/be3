use super::*;

/// The app of what a tab shows stopped, and started again.
#[test]
fn a_tab_shows_on_as_the_dock_joined_in_it_goes_and_comes_back() {
    let laid_out = |shown: DockSpecEntry| {
        DockState::from_spec(&spec(DockSpecNode::Pane(DockSpecPane {
            entries: vec![DockSpecEntry::Tab(TabId::new(3)), shown],
            active: 1,
            ..pane_spec("editors")
        })))
    };
    let joined = || {
        laid_out(DockSpecEntry::Group {
            key: "joined:1".to_owned(),
            kind: DockGroupKind::Pinned,
            root: Box::new(inner(1)),
        })
    };
    let plain = || laid_out(DockSpecEntry::Tab(TabId::new(1)));
    let shows = |state: &DockState| {
        let entry = state.active_entry(leaf_of(state, 3))?;
        state.joined_entry(entry).tab()
    };
    let mut state = joined();
    state.show(TabId::new(10));
    for next in [plain(), joined(), plain()] {
        state = next.following(&state);
        assert_eq!(shows(&state), Some(TabId::new(1)));
        // It is still the one shown last, though another window has the focus.
        let recent = state.recent_tabs()[0];
        assert!([1, 10].map(TabId::new).contains(&recent), "{recent:?}");
    }
}

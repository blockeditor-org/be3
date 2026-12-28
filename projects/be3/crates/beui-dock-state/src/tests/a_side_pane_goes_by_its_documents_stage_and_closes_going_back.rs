use super::*;

/// Document 1 has a dock of its own, with a stage, 10, and a panel, 11, which was shown last when
/// 9 opened beside the document.
#[test]
fn a_side_pane_goes_by_its_documents_stage_and_closes_going_back() {
    let [document, about, stage, panel] = [1, 9, 10, 11].map(TabId::new);
    let mut state = DockState::default();
    state.reconcile(&spec(pane("editors", &[1, 2])));
    let mut bare = pane("joined:1/stage", &[10]);
    if let DockSpecNode::Pane(pane) = &mut bare {
        pane.bare = true;
    }
    let panel_beside = pane("joined:1/panel", &[11]);
    let own = split(
        "joined:1/split",
        Direction::Horizontal,
        0.7,
        bare,
        panel_beside,
    );
    let key = crate::joined_key(document);
    state
        .host_group(document, &key, &own, None)
        .expect("its dock joins");
    state.show(panel);

    let mut with_history = spec(pane("editors", &[1, 2, 9]));
    with_history.opens_in = [(about, DockOpensIn::Beside(document))].into();
    with_history.side_panes = [(about, document)].into();
    state.reconcile(&with_history);
    state
        .host_group(document, &key, &own, None)
        .expect("its dock stays joined");
    assert_eq!(state.stacked_tab(), Some(about));
    let joined = state.hosted_by(document).expect("its dock joined");
    for tab in [about, panel, stage] {
        let of = state.documents_of(Entry::Tab(tab)).shown();
        assert_eq!(of, Entry::Group(joined), "{tab:?}");
    }
    assert!(state.is_side_pane(about) && !state.is_side_pane(panel));

    let back = state.back().expect("it was opened from the document");
    assert!(!state.stays_going_back(back), "opened there, it closes");
    state.keep_side_panes();
    let back = state.back().expect("it still goes back");
    assert!(state.stays_going_back(back), "open before, it stays");
}

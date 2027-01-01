use super::*;

#[test]
fn a_tab_that_opens_where_it_was_dropped_lands_there_as_if_never_elsewhere() {
    let declared = |editors: &[u64]| {
        let mut editors = kept("editors", editors);
        if let DockSpecNode::Pane(pane) = &mut editors {
            pane.area = Some(pane.key.clone());
        }
        let files = locked("files", &[1]);
        spec(split(
            "workspace",
            Direction::Horizontal,
            0.25,
            files,
            editors,
        ))
    };
    let mut state = DockState::default();
    state.reconcile(&declared(&[10, 11]));
    state.show(TabId::new(10));
    let (files, editors) = (leaf_of(&state, 1), leaf_of(&state, 10));
    let into = |leaf, index| DockDrop::Tab { leaf, index };
    let coming = Entry::Tab(TabId::new(12));
    assert!(
        !state.admits(coming, into(files, 1)),
        "no tab opens in the files, whose area is locked"
    );
    assert!(state.admits(coming, into(editors, 1)));

    let first = into(editors, 1);
    let below = DockDrop::Split {
        leaf: editors,
        side: Side::Below,
    };
    state.reconcile(&declared(&[10, 12, 11]));
    state.show(TabId::new(12));
    let opened = state.clone();
    for (drop, row) in [
        (into(editors, 0), vec![12, 10, 11]),
        (first, vec![10, 12, 11]),
        (into(editors, 2), vec![10, 11, 12]),
        (below, vec![10, 11]),
    ] {
        let mut state = opened.clone();
        state.land(coming, drop);
        assert_eq!(tabs(&state, state.entries(editors).to_vec()), row);
        let beside = leaf_of(&state, 12) != editors;
        assert_eq!(beside, row.len() == 2, "{drop:?}");
        let shown = if beside { 10 } else { 12 };
        let entry = Entry::Tab(TabId::new(shown));
        assert_eq!(state.active_entry(editors), Some(entry), "{drop:?}");
    }
    let mut state = opened.clone();
    state.land(coming, into(files, 0));
    assert_eq!(state, opened, "it stays where it opened");

    // The pane made for it is of the area it opened in: it moves back out of that, and others into it.
    let mut state = opened.clone();
    state.land(coming, below);
    let beside = leaf_of(&state, 12);
    let next = Entry::Tab(TabId::new(11));
    assert!(state.admits(next, into(beside, 0)));
    state.drop_entry(next, into(beside, 0));
    assert_eq!(tabs(&state, state.entries(beside).to_vec()), [11, 12]);
    assert!(state.admits(coming, into(editors, 0)));
    state.drop_entry(coming, into(editors, 0));
    assert_eq!(tabs(&state, state.entries(editors).to_vec()), [12, 10]);
}

use super::*;

fn tabs(state: &DockState, entries: Vec<Entry>) -> Vec<u64> {
    let documents = entries.into_iter().flat_map(|entry| state.entry_tabs(entry));
    documents.map(TabId::value).collect()
}

/// Documents 1 and 2 are tabs of their own. A link in 1 opens 3, which is added to its tab; one in
/// 1 again opens 4, which goes right after it.
#[test]
fn a_document_a_link_opens_is_added_to_the_tab_of_the_one_it_was_in() {
    let mut state = DockState::default();
    let linked = |declared: &[u64], links: &[(u64, u64)]| {
        let mut spec = spec(pane("editors", declared));
        let links = links.iter();
        spec.opens_in = links
            .map(|(tab, from)| (TabId::new(*tab), TabId::new(*from)))
            .collect();
        spec
    };
    state.reconcile(&linked(&[1, 2], &[]));
    state.show(TabId::new(1));
    let leaf = leaf_of(&state, 1);

    state.reconcile(&linked(&[1, 2, 3], &[(3, 1)]));
    let tab = state.top_entry(TabId::new(1)).expect("it is open");
    assert_eq!(state.entries(leaf), vec![tab, Entry::Tab(TabId::new(2))]);
    assert_eq!(tabs(&state, state.documents(tab)), [1, 3]);
    assert_eq!(state.focused_tab(), Some(TabId::new(3)), "it is shown");

    let step = state.back().expect("back goes to the link");
    assert_eq!((step.to, step.from), (TabId::new(3), TabId::new(1)));
    state.go_back(false);
    state.reconcile(&linked(&[1, 2, 3, 4], &[(3, 1), (4, 1)]));
    assert_eq!(tabs(&state, state.documents(tab)), [1, 4, 3]);
    assert_eq!(state.focused_tab(), Some(TabId::new(4)));

    // It counts only as the tab is added: 3, taken out, stays out.
    let away = DockDrop::Tab { leaf, index: 2 };
    state.drop_tab(TabId::new(3), away);
    state.reconcile(&linked(&[1, 2, 3, 4], &[(3, 1), (4, 1)]));
    assert_eq!(
        state.top_entry(TabId::new(3)),
        Some(Entry::Tab(TabId::new(3)))
    );

    // One whose link's document is closed by then is a tab of its own.
    state.reconcile(&linked(&[2, 3, 4, 5], &[(5, 1)]));
    assert_eq!(
        state.top_entry(TabId::new(5)),
        Some(Entry::Tab(TabId::new(5)))
    );
}

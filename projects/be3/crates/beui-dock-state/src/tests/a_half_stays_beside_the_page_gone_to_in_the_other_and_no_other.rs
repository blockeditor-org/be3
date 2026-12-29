use super::*;

fn shown(state: &DockState) -> Vec<u64> {
    let tabs = state.stacked_tabs().into_iter();
    tabs.map(TabId::value).collect()
}

/// Documents 1 and 2 show together, with 3 behind 2, and 4 is a tab of its own.
#[test]
fn a_half_stays_beside_the_page_gone_to_in_the_other_and_no_other() {
    let mut state = DockState::new((1..=4).map(TabId::new));
    let tab = |tab: u64| Entry::Tab(TabId::new(tab));
    let below = DockDrop::Half { side: Side::Below };
    state.show(TabId::new(1));
    state.drop_entry(tab(3), below);
    state.drop_entry(tab(2), below);
    state.share_halves(Some(0.3));

    state.show(TabId::new(3));
    assert_eq!(shown(&state), [1, 3], "it is in the pane of a half");
    let half = state.halves().expect("two are shown").second;
    let documents = state.documents_in(half, TabId::new(3));
    assert_eq!(
        (documents.documents, documents.at),
        (vec![tab(3), tab(2)], 0)
    );

    let mut opened = state.clone();
    opened.open(TabId::new(4));
    assert_eq!(shown(&opened), [4]);
    opened.go_back(false);
    assert_eq!(shown(&opened), [1, 3], "back goes to both");
    opened.show(TabId::new(4));
    opened.show(TabId::new(1));
    assert_eq!(shown(&opened), [1], "going to one shows it alone");
    opened.drop_entry(tab(3), below);
    assert_eq!(shown(&opened), [1, 3]);
    assert_eq!(
        opened.halves().map(|halves| halves.second),
        Some(half),
        "the pane it lies in there stays"
    );

    let mut one = state.clone();
    let first = one.halves().expect("two are shown").first;
    one.close(TabId::new(1));
    assert!(one.leaf(first).is_none());
    assert_eq!(one.together(), [], "one pane is left");

    let kept = DockState::from_spec(&state.spec());
    assert_eq!(kept.halves().map(|halves| halves.share), Some(0.3));
    state.share_halves(None);
    assert_eq!(shown(&state), [3], "the one with the focus shows alone");
}

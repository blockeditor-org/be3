use super::*;

const STACKED: DockMode = DockMode::Stacked;
const TILED: DockMode = DockMode::Tiled;

/// The page 5 opens from the first page (1) of the tab 2, and 6 from that.
#[test]
fn a_first_page_is_the_bottom_of_its_tab_only_where_one_tab_shows_at_a_time() {
    let [home, places, document, folder, deeper] = [1, 2, 3, 5, 6].map(TabId::new);
    let mut state = DockState::default();
    state.reconcile(&first_page_beside(&[2, 3], &[]));

    state.show(places);
    assert_eq!(state.stacked_tab(), Some(home), "nothing lies over the tab");
    assert_eq!(state.focused_tab(), Some(places), "and nothing changed");
    assert_eq!(state.shown_tabs(STACKED), [home]);
    assert_eq!(state.shown_tabs(TILED), [home, places]);
    assert_eq!(state.back(), None);

    state.show(home);
    state.reconcile(&first_page_beside(&[2, 3, 5], &[(5, 2)]));
    let step = |from, to| Some(DockStep { from, to });
    assert_eq!(state.stacked_tab(), Some(folder));
    assert_eq!(state.back(), step(home, folder));
    assert_eq!(state.back_from(folder, TILED), step(places, folder));

    state.reconcile(&first_page_beside(&[2, 3, 5, 6], &[(5, 2), (6, 5)]));
    assert_eq!(state.back(), step(folder, deeper));
    let way = state.way_back(home);
    assert_eq!(way.map(|way| way.len()), Some(2));

    // Whatever it was opened over, one opened from the first page goes back there past the rest.
    let mut from_home = DockState::default();
    from_home.reconcile(&first_page_beside(&[2, 3], &[]));
    for (tabs, pages) in [
        (&[2, 3, 5][..], &[(5, 2)][..]),
        (&[2, 3, 5, 6][..], &[(5, 2), (6, 5)][..]),
    ] {
        from_home.show(home);
        from_home.reconcile(&first_page_beside(tabs, pages));
    }
    assert_eq!(from_home.back(), step(home, deeper));
    from_home.go_back(true);
    assert_eq!(from_home.stacked_tab(), Some(home));
    assert_eq!(from_home.left_pages(), [folder, deeper]);

    // Opened from a document, the tab's own page shows as itself and goes back there.
    state = DockState::default();
    state.reconcile(&first_page_beside(&[2, 3], &[]));
    state.show(document);
    state.open(places);
    assert_eq!(state.stacked_tab(), Some(places));
    assert_eq!(state.back(), step(document, places));
    state.go_back(false);
    state.show(places);
    assert_eq!(state.stacked_tab(), Some(home));
}

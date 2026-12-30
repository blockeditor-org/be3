use super::*;

/// The page over document 2 was opened from document 1, which shares its tab.
#[test]
fn in_its_pane_a_page_goes_back_to_what_opened_it_unless_that_shows_beside() {
    let mut state = DockState::default();
    state.reconcile(&linked(&[1, 2], &[]));
    let [first, second, page] = [1, 2, 5].map(TabId::new);
    let leaf = state.find(first).expect("it is open").leaf;
    let onto = Entry::Tab(first);
    let side = Side::Right;
    state.drop_tab(second, DockDrop::Within { leaf, onto, side });
    assert_eq!(state.tab_of(first), state.tab_of(second));
    state.show(first);
    state.reconcile(&laid_over(&[1, 2, 5], &[(5, 2)]));
    assert_eq!(state.focused_tab(), Some(page));
    assert_eq!(state.opened_from(page).next(), Some(first));
    assert!(state.is_shown(first, DockMode::Tiled));
    let back = state.back_from(page, DockMode::Tiled);
    assert_eq!(back.map(|back| back.from), Some(second));
    let back = state.back_from(page, DockMode::Stacked);
    assert_eq!(
        back.map(|back| back.from),
        Some(first),
        "one page at a time"
    );
}

use super::*;

/// They have one place in the dock, their tab's, at each edge of which a pane splits off.
#[test]
fn nothing_is_dropped_into_the_pane_of_pages_over_one_another() {
    let state = paged(&[1, 2], &[(3, 2)]);
    let page = TabId::new(3);
    let pages = state.find(page).expect("it is open").leaf;
    let around = state.find(TabId::new(1)).expect("it is open").leaf;
    let dropped = Entry::Tab(TabId::new(1));
    for side in [Side::Left, Side::Right, Side::Above, Side::Below] {
        let into = |leaf| DockDrop::Split { leaf, side };
        assert!(!state.admits(dropped, into(pages)), "{side:?}");
        assert!(state.admits(dropped, into(around)), "{side:?}");
        let mut after = state.clone();
        after.drop_entry(dropped, into(around));
        assert_eq!(after.pages_beneath(page), [TabId::new(2)]);
    }
    assert!(!state.admits(
        dropped,
        DockDrop::Tab {
            leaf: pages,
            index: 0
        }
    ));
}

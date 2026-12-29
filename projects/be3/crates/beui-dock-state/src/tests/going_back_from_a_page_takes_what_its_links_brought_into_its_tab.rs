use super::*;

#[test]
fn going_back_from_a_page_takes_what_its_links_brought_into_its_tab() {
    let mut state = followed();
    for from in [3, 2] {
        assert_eq!(left(&state), None, "documents of one tab stay");
        let step = state.go_back(false);
        assert_eq!(step.map(|step| step.from), Some(TabId::new(from)));
    }
    assert_eq!(left(&state), Some(vec![2, 3, 4]));

    // Its link pressed again, the document is still one that it brought.
    state.open(TabId::new(3));
    state.go_back(false);
    assert_eq!(left(&state), Some(vec![2, 3, 4]));

    let kept = DockState::from_spec(&state.spec());
    assert_eq!(left(&kept), Some(vec![2, 3, 4]), "once the layout is kept");

    // One gone back from still leads to what opened it.
    state.show(TabId::new(3));
    let from = state.back().map(|step| step.from);
    assert_eq!(from, Some(TabId::new(2)));
}

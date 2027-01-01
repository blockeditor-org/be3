use super::*;

#[test]
fn a_switcher_lists_a_tab_and_its_first_page_as_one() {
    let listed = |state: &DockState| {
        let tabs = state.switchable(state.all_tabs()).into_iter();
        tabs.map(TabId::value).collect::<Vec<_>>()
    };
    let mut state = DockState::default();
    state.reconcile(&first_page_beside(&[2, 3], &[]));
    assert_eq!(listed(&state), [1, 3], "nothing lies over the tab");
    state.show(TabId::new(1));
    state.reconcile(&first_page_beside(&[2, 3, 5], &[(5, 2)]));
    assert_eq!(listed(&state), [2, 5, 3]);
    state.show(TabId::new(3));
    assert_eq!(listed(&state), [2, 5, 3], "the page shown last is kept");
    state.show(TabId::new(5));
    state.go_back(true);
    assert_eq!(listed(&state), [1, 3], "a page gone back from is closing");
}

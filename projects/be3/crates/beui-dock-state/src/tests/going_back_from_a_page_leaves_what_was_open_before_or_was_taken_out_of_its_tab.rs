use super::*;

#[test]
fn going_back_from_a_page_leaves_what_was_open_before_or_was_taken_out_of_its_tab() {
    let mut state = followed();
    let leaf = leaf_of(&state, 1);
    state.drop_tab(TabId::new(4), DockDrop::Tab { leaf, index: 2 });
    state.show(TabId::new(2));
    assert_eq!(left(&state), Some(vec![2, 3]), "4 is a tab of its own");

    state.drop_tab(TabId::new(3), DockDrop::Tab { leaf, index: 2 });
    state.show(TabId::new(2));
    state.open(TabId::new(3));
    assert_eq!(left(&state), None, "in a tab of its own, 3 was open");
    state.go_back(false);
    assert_eq!(left(&state), Some(vec![2]));
}

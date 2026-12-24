use super::*;

#[test]
fn an_item_disabled_while_selected_is_selected_no_more() {
    let _root = crate::reactive::RootScope::new();
    let mut rows = CollectionRows::new();
    rows.click(1, Modifiers::NONE);
    rows.click(4, Modifiers::CTRL);
    rows.disabled.set(vec![1]);
    rows.harness.settle();
    assert_eq!(rows.selected.get_untracked(), [4]);
    assert_eq!(rows.marked(), [4]);
    assert_eq!(rows.drag(4), [4], "nor carried with those that are");
    assert_eq!(rows.click(5, Modifiers::CTRL), [4, 5]);
}

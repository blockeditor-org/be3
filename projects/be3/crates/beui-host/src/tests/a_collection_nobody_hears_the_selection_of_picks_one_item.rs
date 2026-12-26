use super::*;

#[test]
fn a_collection_nobody_hears_the_selection_of_picks_one_item() {
    let _root = crate::reactive::RootScope::new();
    let mut rows = CollectionRows::picking_one();
    rows.click(1, Modifiers::NONE);
    assert_eq!(rows.opened(), [(1, false)]);
    rows.click(3, Modifiers::CTRL);
    assert_eq!(rows.opened(), [(3, true)], "Ctrl opens a row beside");
    assert_eq!(rows.marked(), [1], "and selects nothing");
    rows.click(4, Modifiers::SHIFT);
    assert_eq!(rows.opened(), [(4, false)], "Shift changes nothing");
    assert_eq!(rows.marked(), [4]);
    rows.key(Key::ArrowUp, Modifiers::SHIFT);
    rows.key(Key::A, Modifiers::CTRL);
    assert_eq!(rows.marked(), [4]);
    let list = |rows: &CollectionRows| {
        let nodes = rows.harness.accessible();
        let list = nodes
            .iter()
            .find(|node| node.role() == accesskit::Role::ListBox);
        list.expect("the rows are a list box").is_multiselectable()
    };
    assert!(!list(&rows));
    assert!(list(&CollectionRows::new()), "one that is heard says so");
}

use super::*;

/// The entry open stays the one highlighted; where several are selected, the drag selects its own.
#[test]
fn a_drag_in_a_collection_that_picks_one_leaves_it_picked() {
    let _root = crate::reactive::RootScope::new();
    let mut rows = CollectionRows::picking_one();
    rows.click(1, Modifiers::NONE);
    assert_eq!(rows.drag(3), [3]);
    assert_eq!(rows.marked(), [1]);

    let mut rows = CollectionRows::new();
    rows.click(1, Modifiers::NONE);
    assert_eq!(rows.drag(3), [3]);
    assert_eq!(rows.marked(), [3]);
}

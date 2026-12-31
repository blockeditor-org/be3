use super::*;
use crate::reactive::*;

/// As the layers beneath one that is folded: 8 and 9 have no row.
#[test]
fn what_a_collection_does_not_show_stays_selected_with_the_rest() {
    let _root = crate::reactive::RootScope::new();
    let mut rows = CollectionRows::new();
    rows.selected.set(vec![9, 2]);
    rows.harness.settle();
    assert_eq!(rows.click(1, Modifiers::CTRL), [1, 2, 9]);
    assert_eq!(rows.drag(2), [1, 2, 9], "all of it is dragged");
    assert_eq!(rows.selected.get_untracked(), [1, 2, 9]);

    rows.hold(4);
    rows.let_go(4);
    assert_eq!(rows.selected.get_untracked(), [4], "a finger starts anew");
    rows.selected.set(vec![8]);
    rows.harness.settle();
    assert_eq!(rows.selected.get_untracked(), [8], "chosen elsewhere since");
    rows.tap(3);
    assert_eq!(rows.selected.get_untracked(), [3, 8], "a tap still adds");
}

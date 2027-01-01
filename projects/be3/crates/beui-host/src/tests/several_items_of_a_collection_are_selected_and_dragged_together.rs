use super::*;
use crate::reactive::*;

#[test]
fn several_items_of_a_collection_are_selected_and_dragged_together() {
    let _root = crate::reactive::RootScope::new();
    let mut rows = CollectionRows::new();
    assert_eq!(rows.click(1, Modifiers::NONE), [1]);
    assert_eq!(rows.opened(), [(1, false)]);

    assert_eq!(rows.click(4, Modifiers::CTRL), [1, 4], "Ctrl adds a row");
    assert_eq!(rows.click(1, Modifiers::CTRL), [4], "or takes it out");
    assert_eq!(
        rows.click(2, Modifiers::SHIFT),
        [2, 3, 4],
        "Shift selects from the row last put in"
    );
    assert_eq!(
        rows.click(0, Modifiers::SHIFT),
        [0, 1, 2, 3, 4],
        "and from it again, up to another"
    );
    let logo = Modifiers {
        logo: true,
        ..Modifiers::NONE
    };
    assert_eq!(rows.click(3, logo), [0, 1, 2, 4], "Command does as Ctrl");
    assert_eq!(rows.opened(), [], "none of them opens a row");

    assert_eq!(rows.drag(5), [5], "a drag of another row carries it alone");
    assert_eq!(rows.selected.get_untracked(), [5], "and selects it");
    rows.click(2, Modifiers::CTRL);
    assert_eq!(rows.drag(2), [2, 5], "of a selected one, all of them");
    assert_eq!(rows.selected.get_untracked(), [2, 5]);
    assert_eq!(rows.opened(), [], "a drag is no click");
    assert_eq!(rows.click(5, Modifiers::NONE), [5]);
}

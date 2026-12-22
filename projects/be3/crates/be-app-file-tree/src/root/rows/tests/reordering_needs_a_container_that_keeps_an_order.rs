use super::*;

#[test]
fn reordering_needs_a_container_that_keeps_an_order() {
    let unordered = ChildOperations {
        add: true,
        delete: true,
        replace: true,
        reorder: false,
    };
    assert!(!row_in(Some(CONTAINER), unordered).can_reorder);

    let ordered = ChildOperations {
        reorder: true,
        ..ChildOperations::default()
    };
    assert!(
        !row_in(None, ordered).can_reorder,
        "a block with no container in the tree has no siblings to move among"
    );
    assert!(row_in(Some(CONTAINER), ordered).can_reorder);
}

use super::*;

#[test]
fn deleting_needs_a_container_that_can_delete_children() {
    let refusing = ChildOperations::default();
    assert!(!row_in(Some(CONTAINER), refusing).can_delete);
    assert!(
        row_in(None, refusing).can_delete,
        "a root block is always listed by the root list itself"
    );
    let deleting = ChildOperations {
        delete: true,
        ..refusing
    };
    assert!(row_in(Some(CONTAINER), deleting).can_delete);
}

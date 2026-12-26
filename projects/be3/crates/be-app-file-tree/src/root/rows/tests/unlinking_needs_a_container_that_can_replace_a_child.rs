use super::*;

#[test]
fn unlinking_needs_a_container_that_can_replace_a_child() {
    let refusing = ChildOperations::default();
    assert_eq!(
        row_in(Some(CONTAINER), refusing).unlink,
        Err("This container doesn't support replacing a reference")
    );
    assert_eq!(
        row_in(None, refusing).unlink,
        Err("Loading\u{2026}"),
        "a row with no container is not a reference held anywhere"
    );
    let replacing = ChildOperations {
        replace: true,
        ..refusing
    };
    assert_eq!(row_in(Some(CONTAINER), replacing).unlink, Ok(()));
}

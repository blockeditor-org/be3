use super::*;

#[test]
fn a_document_that_joins_while_it_is_swiped_to_is_gone_to() {
    let mut stack = stack();
    stack.documents();
    let from = stack.title();
    stack.harness.touch(TouchPhase::Start, from);
    let to = stack.drags(from, &[LEFT / 4.0; 2]);
    stack.joins.set(vec![12]);
    let to = stack.drags(to, &[LEFT / 4.0; 2]);
    let left = |stack: &Stack| {
        let node = stack.harness.document().find_test_id("joined.12")?;
        Some(stack.harness.document().node_rect(node)?.left())
    };
    assert!(
        left(&stack).is_some_and(|left| left > 0.0),
        "the page in its place comes along"
    );
    stack.harness.touch(TouchPhase::End, to);
    stack.harness.settle();
    assert_eq!(left(&stack), Some(0.0));
}

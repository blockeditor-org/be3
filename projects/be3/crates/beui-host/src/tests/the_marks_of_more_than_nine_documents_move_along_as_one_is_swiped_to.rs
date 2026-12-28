use super::*;

#[test]
fn the_marks_of_more_than_nine_documents_move_along_as_one_is_swiped_to() {
    let mut stack = stack();
    stack.opens_beside(10..22);
    stack.change(|stack| stack.layout.show(&15));
    stack.harness.settle();
    let left = |stack: &Stack, id: &str| stack.harness.rect(stack.harness.find(id)).left();
    let marks = left(&stack, "dock.marks");
    let shown = left(&stack, "dock.mark");

    let from = stack.title();
    stack.harness.touch(TouchPhase::Start, from);
    let to = stack.drags(from, &[LEFT / 4.0; 3]);
    let moved = left(&stack, "dock.marks");
    assert!(moved < marks, "{moved} from {marks}");
    assert_eq!(
        left(&stack, "dock.mark"),
        shown,
        "the one shown stays amid them"
    );
    stack.harness.touch(TouchPhase::End, to);
    stack.harness.settle();
    assert_eq!(stack.left(16), Some(0.0));
    assert_eq!(left(&stack, "dock.marks"), marks);
}

use super::*;

#[test]
fn the_marks_stay_one_row_as_a_document_closes_while_one_is_swiped_to() {
    let mut stack = stack();
    stack.opens_beside(10..14);
    stack.change(|stack| stack.layout.show(&12));
    stack.harness.settle();
    let from = stack.title();
    stack.harness.touch(TouchPhase::Start, from);
    let to = stack.drags(from, &[LEFT / 4.0; 2]);
    let rows = |stack: &Stack| stack.harness.document().find_test_ids("dock.mark").len();
    assert_eq!(rows(&stack), 1);

    stack.change(|stack| stack.open.update(|open| open.retain(|page| *page != 10)));
    assert_eq!(rows(&stack), 1, "both pages count one document less");
    stack.harness.touch(TouchPhase::End, to);
    stack.harness.settle();
    assert_eq!(stack.left(13), Some(0.0));
}

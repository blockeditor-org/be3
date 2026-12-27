use super::*;

#[test]
fn a_link_to_what_a_page_came_from_goes_there_while_the_page_still_slides_in() {
    let mut stack = stack();
    stack.whole.update(|whole| whole.extend([2, 3, 4]));
    for page in [2, 3] {
        stack.open.update(|open| open.push(page));
        stack.harness.settle();
    }
    stack.open.update(|open| open.push(4));
    stack.harness.frame(Vec::new());
    stack.harness.frame(Vec::new());
    assert!(stack.left(4).is_some_and(|left| left > 0.0));

    let layout = stack.layout;
    with_reactive_scope(stack.harness.document_mut(), || layout.open(&2));
    stack.harness.settle();
    assert_eq!(stack.layout.shown(), Some(2));
    assert_eq!(stack.left(2), Some(0.0));
    assert_eq!(stack.closed.get_untracked(), vec![TabId::new(4)]);
}

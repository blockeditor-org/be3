use super::*;

#[test]
fn opening_a_page_the_one_shown_came_from_slides_back_to_it_past_those_between() {
    let mut stack = stack();
    stack.whole.update(|whole| whole.extend([2, 3, 4]));
    for page in [2, 3, 4] {
        stack.open.update(|open| open.push(page));
        stack.harness.settle();
    }
    assert_eq!(stack.layout.shown(), Some(4));

    let layout = stack.layout;
    with_reactive_scope(stack.harness.document_mut(), || layout.open(&2));
    stack.harness.frame(Vec::new());
    stack.harness.frame(Vec::new());
    let left = stack.left(4).expect("the page shown slides away");
    assert!(left > 0.0 && left < VIEWPORT.x, "{left}");
    stack.harness.settle();
    assert_eq!(stack.layout.shown(), Some(2));
    assert_eq!(stack.left(2), Some(0.0));
    assert_eq!(
        stack.closed.get_untracked(),
        vec![TabId::new(4)],
        "back closes what it leaves, and those between stay"
    );

    let back = stack.harness.center(stack.harness.find("dock.back"));
    stack.harness.click(back);
    stack.harness.settle();
    assert_eq!(stack.layout.shown(), Some(FILES));

    with_reactive_scope(stack.harness.document_mut(), || layout.show(&3));
    stack.harness.settle();
    assert_eq!(stack.layout.shown(), Some(3));
    assert!(
        stack.harness.document().find_test_id("dock.back").is_none(),
        "one gone back past was switched to, not opened"
    );
}

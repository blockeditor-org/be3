use super::*;

#[test]
fn a_page_switched_to_is_there_at_once_and_goes_back_where_it_did() {
    let mut stack = stack();
    stack.whole.update(|whole| whole.extend([2, 3]));
    for page in [2, 3] {
        stack.open.update(|open| open.push(page));
        stack.harness.settle();
    }

    stack.change(|stack| stack.layout.show(&2));
    assert_eq!(
        stack.left(2),
        Some(0.0),
        "a page switched to does not slide"
    );
    let back = stack.harness.center(stack.harness.find("dock.back"));
    stack.harness.click(back);
    stack.harness.settle();
    assert_eq!(stack.layout.shown(), Some(FILES), "the files opened it");

    stack.change(|stack| stack.layout.open(&3));
    assert_eq!(
        stack.left(3),
        Some(VIEWPORT.x),
        "an open page opened slides"
    );
}

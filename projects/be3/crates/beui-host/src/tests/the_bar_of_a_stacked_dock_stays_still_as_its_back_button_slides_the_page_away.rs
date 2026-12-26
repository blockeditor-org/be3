use super::*;

#[test]
fn the_bar_of_a_stacked_dock_stays_still_as_its_back_button_slides_the_page_away() {
    let mut stack = stack();
    stack.whole.update(|whole| whole.push(2));
    stack.change(|stack| stack.open.update(|open| open.push(2)));
    let at = |stack: &Stack, id: &str| {
        let document = stack.harness.document();
        document
            .find_test_id(id)
            .and_then(|node| document.node_rect(node))
    };
    let bar = at(&stack, "dock.stack");
    stack.slides();
    assert_eq!(at(&stack, "dock.stack"), bar);

    let back = at(&stack, "dock.back").expect("a page opened over another has a way back");
    stack.harness.click(back.center());
    let mut lefts = Vec::new();
    while let Some(left) = stack.left(2) {
        assert_eq!(at(&stack, "dock.stack"), bar);
        lefts.push(left);
        assert!(lefts.len() < 100, "it leaves: {lefts:?}");
        stack.harness.frame(Vec::new());
    }
    assert!(lefts.len() > 5 && lefts.is_sorted(), "{lefts:?}");
    assert_eq!(stack.closed.get_untracked(), vec![TabId::new(2)]);
    assert_eq!(at(&stack, "dock.back"), None);
}

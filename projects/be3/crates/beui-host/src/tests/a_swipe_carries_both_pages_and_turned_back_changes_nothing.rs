use super::*;

#[test]
fn a_swipe_carries_both_pages_and_turned_back_changes_nothing() {
    let mut stack = stack();
    stack.documents();
    let at = |stack: &Stack, id: &str| {
        let document = stack.harness.document();
        document
            .find_test_id(id)
            .and_then(|node| document.node_rect(node))
    };
    let bar = at(&stack, "dock.stack");
    let from = stack.title();
    stack.harness.touch(TouchPhase::Start, from);
    let mut finger = from;
    for _ in 0..4 {
        finger = stack.drags(finger, &[LEFT / 4.0]);
        let (page, next) = (stack.left(11), stack.left(12));
        let page = page.expect("the page follows the finger");
        assert_eq!(next, Some(page + VIEWPORT.x), "the next lies beside it");
        assert_eq!(at(&stack, "dock.stack"), bar);
    }
    // Over to the other side, then let go where it began.
    finger = stack.drags(finger, &[RIGHT / 2.0; 4]);
    let page = stack.left(11).expect("the page follows the finger");
    assert_eq!(stack.left(10), Some(page - VIEWPORT.x));
    assert_eq!(stack.left(12), None);
    finger = stack.drags(finger, &[LEFT / 2.0, LEFT / 4.0]);
    stack.harness.pause(Duration::from_millis(200));
    stack.harness.touch(TouchPhase::End, finger);
    stack.harness.settle();
    assert_eq!(stack.left(11), Some(0.0));
    assert_eq!([stack.left(10), stack.left(12)], [None, None]);
    assert!(at(&stack, "dock.switcher.tab.11").is_none(), "no press");
}

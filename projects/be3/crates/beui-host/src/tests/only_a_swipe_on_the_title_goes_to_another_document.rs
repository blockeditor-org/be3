use super::*;

#[test]
fn only_a_swipe_on_the_title_goes_to_another_document() {
    let mut stack = stack();
    stack.documents();
    let page = stack.harness.center(stack.harness.find("content.11"));
    let back = stack.harness.center(stack.harness.find("dock.back"));
    for (from, by) in [
        (stack.title(), vec2(0.0, 120.0)),
        (page, LEFT),
        (back, RIGHT),
    ] {
        stack.harness.touch(TouchPhase::Start, from);
        let to = stack.drags(from, &[by / 4.0; 4]);
        assert_eq!(stack.left(11), Some(0.0), "from {from:?}");
        stack.harness.touch(TouchPhase::End, to);
        stack.harness.settle();
        assert_eq!(stack.left(11), Some(0.0), "from {from:?}");
    }
}

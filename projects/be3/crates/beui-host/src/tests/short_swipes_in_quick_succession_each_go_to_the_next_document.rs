use super::*;

#[test]
fn short_swipes_in_quick_succession_each_go_to_the_next_document() {
    let mut stack = stack();
    stack.opens_beside(10..15);
    stack.change(|stack| stack.layout.show(&10));
    stack.harness.settle();
    for _ in 0..4 {
        let from = stack.title();
        stack.harness.touch(TouchPhase::Start, from);
        let to = stack.drags(from, &[vec2(-15.0, 0.0); 3]);
        stack.harness.touch(TouchPhase::End, to);
        stack.harness.pause(Duration::from_millis(30));
    }
    stack.harness.settle();
    assert_eq!(stack.left(14), Some(0.0));
}

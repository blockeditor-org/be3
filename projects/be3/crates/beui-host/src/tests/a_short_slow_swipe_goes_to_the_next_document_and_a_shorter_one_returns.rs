use super::*;

#[test]
fn a_short_slow_swipe_goes_to_the_next_document_and_a_shorter_one_returns() {
    let mut stack = stack();
    stack.documents();
    let slowly = |stack: &mut Stack, steps: usize| {
        let from = stack.title();
        stack.harness.touch(TouchPhase::Start, from);
        let to = stack.drags(from, &vec![vec2(-2.0, 0.0); steps]);
        stack.harness.pause(Duration::from_millis(100));
        stack.harness.touch(TouchPhase::End, to);
        stack.harness.settle();
    };
    slowly(&mut stack, 13);
    assert_eq!(stack.left(11), Some(0.0), "26 points are too few");
    slowly(&mut stack, 16);
    assert_eq!(stack.left(12), Some(0.0), "32 are enough");
}

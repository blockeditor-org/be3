use super::*;

#[test]
fn three_swipes_on_a_stacked_docks_title_go_through_three_documents() {
    let mut stack = stack();
    stack.documents();
    stack.swipe(RIGHT);
    stack.harness.settle();
    assert_eq!(stack.left(10), Some(0.0));
    assert_eq!(stack.left(11), None);

    stack.swipe(LEFT);
    stack.harness.pause(Duration::from_millis(30));
    assert!(stack.left(10).is_some(), "it is still on its way");
    let from = stack.title();
    stack.harness.touch(TouchPhase::Start, from);
    let to = stack.drags(from, &[LEFT / 4.0; 4]);
    let left = stack.left(11).expect("the move before ended at once");
    assert_eq!(stack.left(10), None);
    assert_eq!(stack.left(12), Some(left + VIEWPORT.x));
    stack.harness.touch(TouchPhase::End, to);
    stack.harness.pause(Duration::from_millis(30));
    // There is none after the last: it gives a little and comes back.
    let from = stack.title();
    stack.harness.touch(TouchPhase::Start, from);
    let to = stack.drags(from, &[LEFT / 4.0; 4]);
    let left = stack.left(12).expect("the last is shown at once");
    assert!(left < 0.0 && left > LEFT.x, "{left}");
    stack.harness.touch(TouchPhase::End, to);
    stack.harness.settle();
    assert_eq!(stack.left(12), Some(0.0));
    assert_eq!(stack.closed.get_untracked(), Vec::new(), "all stay open");
    let back = stack.harness.document().find_test_id("dock.back");
    assert!(back.is_some(), "it keeps what it was opened from");
}

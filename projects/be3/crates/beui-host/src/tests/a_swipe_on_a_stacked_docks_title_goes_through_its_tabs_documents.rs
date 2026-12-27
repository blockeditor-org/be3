use super::*;
use crate::{PreferenceLayer, PreferenceSource};
use std::time::Duration;

const LEFT: Vec2 = vec2(-120.0, 0.0);
const RIGHT: Vec2 = vec2(120.0, 0.0);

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

#[test]
fn a_swipe_with_motion_reduced_is_there_as_it_is_let_go() {
    let mut stack = stack();
    stack.documents();
    stack.harness.context().preferences().set_layer(
        PreferenceSource::System,
        PreferenceLayer {
            motion: Some(Motion::Instant),
            ..PreferenceLayer::EMPTY
        },
    );
    stack.harness.settle();
    stack.swipe(LEFT);
    assert_eq!(stack.left(12), Some(0.0));
    assert_eq!(stack.left(11), None);
}

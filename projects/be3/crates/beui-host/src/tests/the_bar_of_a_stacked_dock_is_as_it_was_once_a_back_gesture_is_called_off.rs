use super::*;
use beui::{BackEdge, BackGesture};

/// What the bar draws: where it is, and each of its titles and buttons with where they are.
fn bar(stack: &Stack) -> (Rect, Vec<(String, Rect)>) {
    let document = stack.harness.document();
    let mut parts = Vec::new();
    for id in ["dock.back", "dock.switch"] {
        for node in document.find_test_ids(id) {
            parts.push((id.to_owned(), stack.harness.rect(node)));
        }
    }
    (stack.harness.rect(stack.harness.find("dock.stack")), parts)
}

#[test]
fn the_bar_of_a_stacked_dock_is_as_it_was_once_a_back_gesture_is_called_off() {
    let mut stack = stack();
    stack.whole.update(|whole| whole.push(2));
    stack.change(|stack| stack.open.update(|open| open.push(2)));
    stack.harness.settle();
    let (slab, parts) = bar(&stack);
    let back = |stack: &mut Stack, gesture| {
        stack.harness.frame(vec![Input::Back(gesture)]);
    };
    let edge = BackEdge::Left;
    back(&mut stack, BackGesture::Started { edge });
    for progress in [1.0 / 3.0, 2.0 / 3.0, 0.0] {
        back(&mut stack, BackGesture::Progressed(progress));
        let left = stack.left(2).expect("the page follows the gesture");
        assert_eq!(left > 0.0, progress > 0.0, "{left} at {progress}");
        assert_eq!(bar(&stack).0, slab, "at {progress}");
    }
    back(&mut stack, BackGesture::Cancelled);
    stack.harness.settle();
    assert_eq!(bar(&stack), (slab, parts));
    assert_eq!(stack.closed.get_untracked(), Vec::new());
}

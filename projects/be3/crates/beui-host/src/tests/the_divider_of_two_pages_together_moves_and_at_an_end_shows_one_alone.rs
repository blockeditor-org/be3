use super::*;

fn page(stack: &Stack, id: u64) -> Option<Rect> {
    let document = stack.harness.document();
    document.node_rect(document.find_test_id(&format!("content.{id}"))?)
}

/// Page 3 above page 2 on a phone, put there from the switcher's More.
fn together() -> Stack {
    let mut stack = pages(PHONE_VIEWPORT);
    for id in [2, 3] {
        stack.open(id, true);
        stack.harness.settle();
    }
    for id in [
        "dock.switch",
        "dock.switcher.menu.2",
        "dock.switcher.menu.2.dock.put-beside",
    ] {
        let at = stack.harness.center(stack.harness.find(id));
        stack.harness.click(at);
        stack.harness.settle();
    }
    stack
}

fn pull(stack: &mut Stack, to: f32) {
    let from = stack.harness.find("dock.halves.splitter");
    let from = stack.harness.center(from);
    stack.harness.touch(TouchPhase::Start, from);
    let steps = [vec2(0.0, (to - from.y) / 4.0); 4];
    let to = stack.drags(from, &steps);
    stack.harness.settle();
    stack.harness.touch(TouchPhase::End, to);
    stack.harness.settle();
}

#[test]
fn the_divider_of_two_pages_together_moves_and_at_an_end_shows_one_alone() {
    let whole = {
        let stack = pages(PHONE_VIEWPORT);
        page(&stack, 1).unwrap()
    };
    let bar = whole.top();
    let mut stack = together();
    let (above, below) = (page(&stack, 3).unwrap(), page(&stack, 2).unwrap());
    assert!((above.height() - below.height()).abs() < 2.0);

    pull(&mut stack, 250.0);
    let (above, below) = (page(&stack, 3).unwrap(), page(&stack, 2).unwrap());
    assert!((above.bottom() - 250.0).abs() < 12.0, "{above:?}");
    assert!((below.top() - bar - 250.0).abs() < 12.0, "{below:?}");

    for (end, left, gone) in [(0.0, 2, 3), (PHONE_VIEWPORT.y, 3, 2)] {
        let mut stack = together();
        pull(&mut stack, end);
        assert_eq!(page(&stack, gone), None);
        assert_eq!(page(&stack, left), Some(whole));
        stack.harness.resize(WIDE_VIEWPORT);
        stack.harness.settle();
        assert!(
            page(&stack, gone).is_some(),
            "the split stays in the layout"
        );
    }
}

use super::*;

/// Holds the card of `page` in the switcher until it lifts, and lets go of it at `to`.
fn drop_card(stack: &mut Stack, page: u64, to: Pos2) {
    let title = stack.title();
    stack.harness.click(title);
    stack.harness.settle();
    let card = stack.harness.find(&format!("dock.switcher.tab.{page}"));
    let card = stack.harness.center(card);
    stack.harness.touch(TouchPhase::Start, card);
    stack.harness.advance(crate::input::LONG_PRESS_DELAY);
    stack.harness.settle();
    stack.harness.touch(TouchPhase::Move, to);
    stack.harness.settle();
    assert!(
        stack.harness.document().find_test_id("dock.drop").is_some(),
        "it shows where it would be"
    );
    stack.harness.touch(TouchPhase::End, to);
    stack.harness.settle();
}

fn page(stack: &Stack, id: u64) -> Rect {
    stack.harness.rect(stack.harness.find(&format!("content.{id}")))
}

#[test]
fn a_card_dropped_on_a_half_shows_beside_the_page_there_was() {
    for size in [PHONE_VIEWPORT, LANDSCAPE_PHONE_VIEWPORT] {
        for leads in [true, false] {
            let mut stack = pages(size);
            for id in [2, 3] {
                stack.open(id, true);
                stack.harness.settle();
            }
            let upright = size.y > size.x;
            let share = if leads { 0.25 } else { 0.75 };
            let to = match upright {
                true => pos2(size.x / 2.0, size.y * share),
                false => pos2(size.x * share, size.y / 2.0),
            };
            drop_card(&mut stack, 2, to);
            let (dropped, stays) = (page(&stack, 2), page(&stack, 3));
            let (first, second) = match leads {
                true => (dropped, stays),
                false => (stays, dropped),
            };
            match upright {
                true => {
                    assert!(first.bottom() <= second.top(), "{first:?} {second:?}");
                    assert_eq!((first.width(), second.width()), (size.x, size.x));
                }
                false => {
                    assert!(first.right() <= second.left(), "{first:?} {second:?}");
                    assert_eq!((first.height(), second.height()), (size.y, size.y));
                }
            }
            assert!(stack.harness.document().find_test_id("dock.drop").is_none());

            stack.harness.resize(WIDE_VIEWPORT);
            stack.harness.settle();
            let shown = stack.shown();
            assert!(
                shown.contains(&2) && shown.contains(&3),
                "opened wide, the two are split: {shown:?}"
            );
        }
    }
}

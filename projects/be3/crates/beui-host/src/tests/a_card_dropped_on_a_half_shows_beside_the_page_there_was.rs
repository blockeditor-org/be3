use super::*;

#[test]
fn a_card_dropped_on_a_half_shows_beside_the_page_there_was() {
    for size in [PHONE_VIEWPORT, LANDSCAPE_PHONE_VIEWPORT] {
        for leads in [true, false] {
            let mut stack = pages(size);
            stack.harness.safe_area = BARS;
            for id in [2, 3] {
                stack.open(id, true);
                stack.harness.settle();
            }
            let alone = page(&stack, 3);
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
                    assert_eq!(first.top(), alone.top(), "clear of the status bar");
                    assert_eq!(second.bottom(), alone.bottom(), "and of the home bar");
                }
                false => {
                    assert!(first.right() <= second.left(), "{first:?} {second:?}");
                    let bottom = alone.bottom();
                    assert_eq!((first.bottom(), second.bottom()), (bottom, bottom));
                    assert_eq!(first.top(), second.top(), "each under its bar");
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

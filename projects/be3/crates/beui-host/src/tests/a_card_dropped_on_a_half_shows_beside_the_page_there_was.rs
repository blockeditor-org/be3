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
    let before = pages_shown(stack);
    stack.harness.touch(TouchPhase::End, to);
    stack.harness.frame(Vec::new());
    assert_eq!(pages_shown(stack), before, "let go, it is as it showed");
    stack.harness.settle();
    assert_eq!(pages_shown(stack), before);
}

/// Where each page starts, which a carry lays out no other size, and how many have an arrow back.
fn pages_shown(stack: &Stack) -> (Vec<Pos2>, usize) {
    let document = stack.harness.document();
    let pages = [2, 3].map(|id| format!("content.{id}"));
    let pages = pages.iter().flat_map(|id| document.find_test_ids(id));
    let mut pages: Vec<Pos2> = pages.map(|page| stack.harness.rect(page).min).collect();
    pages.sort_by(|a, b| (a.x + a.y).total_cmp(&(b.x + b.y)));
    (pages, document.find_test_ids("dock.back").len())
}

fn page(stack: &Stack, id: u64) -> Rect {
    stack
        .harness
        .rect(stack.harness.find(&format!("content.{id}")))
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
                    assert_eq!((first.bottom(), second.bottom()), (size.y, size.y));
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

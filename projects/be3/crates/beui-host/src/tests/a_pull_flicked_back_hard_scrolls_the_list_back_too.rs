use super::*;
use crate::reactive::*;

/// What a flick has left once the sheet's pull is back goes into the list, as in one scroll.
#[test]
fn a_pull_flicked_back_hard_scrolls_the_list_back_too() {
    let _root = crate::reactive::RootScope::new();
    let sheet = NodeRef::new();
    let closed = create_signal(0);
    let rows = create_signal(SHEET_ROWS);
    let document = sheet_around_a_list(styled::Detent::High, sheet, closed, rows);
    let mut harness = Harness::sized(document, Vec2::new(400.0, 600.0));
    harness.settle();
    let sheet = sheet.get();
    let list = harness.find("list");
    let handle = harness.find("sheet.handle");
    let rested = harness.rect(handle).top();
    let top = harness.document().scroll_offset(sheet);

    let mut at = pos2(200.0, 500.0);
    harness.touch(TouchPhase::Start, at);
    for _ in 0..60 {
        at.y -= 20.0;
        harness.touch(TouchPhase::Move, at);
    }
    let end = harness.document().scroll_offset(list);
    harness.pause(Duration::from_millis(200));
    for _ in 0..3 {
        at.y += 30.0;
        harness.touch(TouchPhase::Move, at);
    }
    assert_eq!(
        harness.document().scroll_offset(list),
        end,
        "let go while it is still pulled"
    );
    assert!(harness.rect(handle).top() < rested);
    harness.touch(TouchPhase::End, at);
    harness.settle();
    let back = harness.document().scroll_offset(list);
    assert!(
        back < end - 20.0,
        "the list goes back, to {back} from {end}"
    );
    assert_eq!(harness.rect(handle).top(), rested);
    assert_eq!(harness.document().scroll_offset(sheet), top);
}

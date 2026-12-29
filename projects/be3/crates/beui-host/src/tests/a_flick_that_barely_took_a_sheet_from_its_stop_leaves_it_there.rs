use super::*;
use crate::reactive::*;

/// A flick through a list near its start that ends in the sheet has its speed from the list: the
/// sheet is nudged, not thrown.
#[test]
fn a_flick_that_barely_took_a_sheet_from_its_stop_leaves_it_there() {
    let _root = crate::reactive::RootScope::new();
    let sheet = NodeRef::new();
    let closed = create_signal(0);
    let rows = create_signal(SHEET_ROWS);
    let document = sheet_around_a_list(styled::Detent::High, sheet, closed, rows);
    let mut harness = Harness::sized(document, Vec2::new(400.0, 600.0));
    harness.settle();
    let sheet = sheet.get();
    let list = harness.find("list");
    let raised = |harness: &Harness| harness.document().scroll_offset(sheet);
    let top = raised(&harness);

    harness.finger_drag_and_hold(pos2(200.0, 400.0), pos2(200.0, 350.0));
    harness.settle();
    let scrolled = harness.document().scroll_offset(list);
    assert!(
        (10.0..60.0).contains(&scrolled),
        "near its start, {scrolled}"
    );

    let mut at = pos2(200.0, 250.0);
    harness.touch(TouchPhase::Start, at);
    while raised(&harness) == top && at.y < 550.0 {
        at.y += 30.0;
        harness.touch(TouchPhase::Move, at);
    }
    let lowered = top - raised(&harness);
    assert!(lowered > 0.0 && lowered < 40.0, "a little, {lowered}");
    harness.touch(TouchPhase::End, at);
    harness.settle();
    assert_eq!(raised(&harness), top, "it comes back");
    assert_eq!(closed.get_untracked(), 0);
}

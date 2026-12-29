use super::*;
use crate::reactive::*;

/// What is left once neither can go on pulls the sheet, with all that stays in it around the list, and
/// a fling at the list's end does as much.
#[test]
fn a_list_pulled_past_its_end_bounces_the_whole_sheet_around_it() {
    let _root = crate::reactive::RootScope::new();
    let sheet = NodeRef::new();
    let closed = create_signal(0);
    let rows = create_signal(SHEET_ROWS);
    let document = sheet_around_a_list(styled::Detent::High, sheet, closed, rows);
    let mut harness = Harness::sized(document, Vec2::new(400.0, 600.0));
    harness.settle();
    let list = harness.find("list");
    let parts = ["sheet.handle", "search", "list", "cancel"].map(|part| harness.find(part));
    let tops = |harness: &Harness| parts.map(|part| harness.rect(part).top());
    let rested = tops(&harness);
    // How far all of it is moved, as one.
    let lifted = |harness: &Harness| {
        let moved = tops(harness);
        let by = rested[0] - moved[0];
        for (moved, rested) in moved.iter().zip(rested) {
            assert!((rested - moved - by).abs() < 0.1, "{moved} from {rested}");
        }
        by
    };

    harness.touch(TouchPhase::Start, pos2(200.0, 500.0));
    for step in 1..=60 {
        harness.touch(TouchPhase::Move, pos2(200.0, 500.0 - step as f32 * 20.0));
    }
    let end = harness.document().scroll_offset(list);
    let pulled = lifted(&harness);
    assert!(end > 700.0, "the list is at its end, {end}");
    assert!(pulled > 20.0, "and the sheet is pulled up, by {pulled}");
    harness.touch(TouchPhase::Move, pos2(200.0, -600.0));
    assert!(lifted(&harness) < pulled, "turned round, that goes first");
    assert_eq!(harness.document().scroll_offset(list), end);
    harness.pause(Duration::from_millis(200));
    harness.touch(TouchPhase::End, pos2(200.0, -600.0));
    harness.settle();
    assert_eq!(lifted(&harness), 0.0, "let go, it springs back");
    assert_eq!(harness.document().scroll_offset(list), end);

    harness.finger_drag_and_hold(pos2(200.0, 200.0), pos2(200.0, 300.0));
    harness.settle();
    harness.finger_drag(&[pos2(200.0, 400.0), pos2(200.0, 370.0), pos2(200.0, 340.0)]);
    assert_eq!(lifted(&harness), 0.0);
    let mut highest = 0.0_f32;
    for _ in 0..120 {
        harness.frame(Vec::new());
        highest = highest.max(lifted(&harness));
    }
    assert!(highest > 2.0, "flung at the end, it bounces, by {highest}");
    harness.settle();
    assert_eq!(lifted(&harness), 0.0);
}

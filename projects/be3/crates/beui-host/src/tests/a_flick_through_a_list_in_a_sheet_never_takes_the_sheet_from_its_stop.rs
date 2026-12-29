use super::*;
use crate::reactive::*;

/// The speed a finger leaves in the list goes on into the sheet as a nudge, from which it comes
/// back; one that moved the sheet itself throws it.
#[test]
fn a_flick_through_a_list_in_a_sheet_never_takes_the_sheet_from_its_stop() {
    let _root = crate::reactive::RootScope::new();
    let sheet = NodeRef::new();
    let closed = create_signal(0);
    let rows = create_signal(SHEET_ROWS);
    let document = sheet_around_a_list(styled::Detent::Middle, sheet, closed, rows);
    let mut harness = Harness::sized(document, Vec2::new(400.0, 600.0));
    harness.settle();
    let sheet = sheet.get();
    let list = harness.find("list");
    let raised = |harness: &Harness| harness.document().scroll_offset(sheet);
    let scrolled = |harness: &Harness| harness.document().scroll_offset(list);
    let flick = |harness: &mut Harness, from: f32, by: f32| {
        let path: Vec<_> = (0..4)
            .map(|step| pos2(200.0, from + by * step as f32 / 3.0))
            .collect();
        harness.finger_drag(&path);
    };

    flick(&mut harness, 450.0, -100.0);
    harness.settle();
    let top = raised(&harness);
    assert!(top > 500.0, "a flick up raises the sheet to its top, {top}");
    assert_eq!(scrolled(&harness), 0.0, "and leaves the list");

    flick(&mut harness, 400.0, -150.0);
    harness.settle();
    assert_eq!(raised(&harness), top);
    assert!(
        scrolled(&harness) > 200.0,
        "the next goes through the list, to {}",
        scrolled(&harness)
    );

    let mut lowest = top;
    for _ in 0..4 {
        flick(&mut harness, 200.0, 150.0);
        assert_eq!(raised(&harness), top, "let go before the list's start");
        for _ in 0..120 {
            harness.frame(Vec::new());
            lowest = lowest.min(raised(&harness));
        }
        harness.settle();
        if scrolled(&harness) == 0.0 {
            break;
        }
    }
    assert_eq!(scrolled(&harness), 0.0, "a flick down reaches its start");
    assert!(
        (top - 150.0..top - 2.0).contains(&lowest),
        "which pulls the sheet a little, to {lowest}"
    );
    assert_eq!(raised(&harness), top, "and it comes back");
    assert_eq!(closed.get_untracked(), 0);

    flick(&mut harness, 200.0, 150.0);
    harness.settle();
    assert!(
        raised(&harness) < top,
        "one that lowered the sheet itself throws it down"
    );
}

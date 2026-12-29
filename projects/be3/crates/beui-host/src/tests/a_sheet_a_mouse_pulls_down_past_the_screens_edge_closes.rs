use super::*;
use crate::reactive::*;

/// Pulled by its handle farther down than it is high, the first thing done with it, a sheet asks to
/// close once its pull is back; kept open, it rises again.
#[test]
fn a_sheet_a_mouse_pulls_down_past_the_screens_edge_closes() {
    let _root = crate::reactive::RootScope::new();
    let sheet = NodeRef::new();
    let closed = create_signal(0);
    let rows = create_signal(SHEET_ROWS);
    let document = sheet_around_a_list(styled::Detent::Middle, sheet, closed, rows);
    let mut harness = Harness::sized(document, Vec2::new(400.0, 600.0));
    harness.settle();
    let handle = harness.center(harness.find("sheet.handle"));
    let raised = sheet_raised(&harness, sheet.get());
    harness.down(handle, PointerButton::Primary);
    for step in 1..=8 {
        let to = handle + vec2(0.0, (raised + 80.0) * step as f32 / 8.0);
        harness.hover(to);
    }
    harness.up(handle + vec2(0.0, raised + 80.0), PointerButton::Primary);
    harness.settle();
    assert_eq!(closed.get_untracked(), 1);
    assert_eq!(sheet_raised(&harness, sheet.get()), raised);
}

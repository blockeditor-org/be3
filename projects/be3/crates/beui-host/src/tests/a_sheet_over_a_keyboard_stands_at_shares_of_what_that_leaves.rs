use be_lib_window_system::app::SafeArea;

use super::*;
use crate::reactive::*;

/// A keyboard that comes up under a sheet lifts it by its height: half open it shows half of what
/// the keyboard leaves of the screen, and as much of what it holds.
#[test]
fn a_sheet_over_a_keyboard_stands_at_shares_of_what_that_leaves() {
    const KEYBOARD: f32 = 300.0;
    let _root = RootScope::new();
    let sheet = NodeRef::new();
    let document = sheet_of_rows(styled::Detent::Middle, sheet, create_signal(0));
    let mut harness = Harness::sized(document, Vec2::new(400.0, 800.0));
    harness.settle();
    let sheet = sheet.get();
    let raised = |harness: &Harness| harness.document().scroll_offset(sheet);
    assert_eq!(raised(&harness), 400.0);

    harness.safe_area = SafeArea {
        bottom: KEYBOARD,
        ..SafeArea::default()
    };
    harness.settle();
    assert_eq!(raised(&harness), KEYBOARD + 250.0, "half of the 500 left");
    let nodes = harness.accessible();
    let handle = nodes
        .iter()
        .find(|node| node.label() == Some("Sheet height"));
    let handle = handle.expect("the sheet has a handle");
    assert_eq!(handle.value(), Some("Stop 2 of 3"));
    assert_eq!(handle.numeric_value().map(f64::round), Some(50.0));

    harness.safe_area = SafeArea::default();
    harness.settle();
    assert_eq!(raised(&harness), 400.0, "and down again as it goes");
}

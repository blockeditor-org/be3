use super::*;
use crate::reactive::*;

/// A sheet floats a little in from the window's sides and foot, and what shows there is the page.
#[test]
fn a_press_in_a_sheets_margin_lands_outside_it() {
    let _root = RootScope::new();
    let closed = create_signal(0);
    let document = sheet_of_rows(styled::Detent::Middle, NodeRef::new(), closed);
    let mut harness = Harness::sized(document, vec2(400.0, 600.0));
    harness.settle();
    harness.click(pos2(200.0, 450.0));
    assert_eq!(
        closed.get_untracked(),
        0,
        "a press on the sheet stays in it"
    );
    for (asked, at) in [pos2(4.0, 450.0), pos2(396.0, 450.0), pos2(200.0, 596.0)]
        .into_iter()
        .enumerate()
    {
        harness.click(at);
        assert_eq!(closed.get_untracked(), asked + 1, "a press at {at:?}");
        harness.settle();
    }
}

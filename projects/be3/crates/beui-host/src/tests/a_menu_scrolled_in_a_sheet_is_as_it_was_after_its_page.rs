use super::*;

/// The page shows from its top, and the list, once back, where it was scrolled to; so it does while
/// the page slides in and out.
#[test]
fn a_menu_scrolled_in_a_sheet_is_as_it_was_after_its_page() {
    let _root = crate::reactive::RootScope::new();
    let mut harness = PagedMenu::scrolled();
    let scrolled = harness.top_of("move").expect("the list is there");

    harness.tap_on("move");
    assert_eq!(
        harness.top_of("move"),
        Some(scrolled),
        "the list stays where it was as its page comes"
    );
    harness.settle();
    let handle = harness.rect(harness.find("sheet.handle"));
    let back = harness.rect(harness.find("move.back"));
    assert!(
        back.top() >= handle.bottom() && back.bottom() <= PagedMenu::SCREEN.y,
        "the page shows from its top: {handle:?}, {back:?}"
    );

    harness.tap_on("move.back");
    for frame in 0..400 {
        if let Some(row) = harness.top_of("move")
            && harness.document().find_test_id("move.back").is_none()
        {
            assert!(
                (row - scrolled).abs() < 1.0,
                "frame {frame}: the list came back at {row}, not {scrolled}"
            );
        }
        harness.frame(Vec::new());
    }
    harness.settle();
    assert_eq!(harness.top_of("move"), Some(scrolled));
}

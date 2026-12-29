use super::*;

/// The page is lower than the list's lowest stop, so what the sheet settles on is its top, not
/// that stop.
#[test]
fn a_short_menu_pages_sheet_let_go_of_leads_back_to_the_list_as_it_was() {
    let _root = crate::reactive::RootScope::new();
    let mut harness = PagedMenu::scrolled();
    let scrolled = harness.top_of("copy").expect("the list is there");
    let raised = harness.top_of("sheet.handle");
    harness.tap_on("copy");
    harness.settle();
    let grip = harness.center(harness.find("sheet.handle"));
    harness.touch(TouchPhase::Start, grip);
    harness.touch(TouchPhase::Move, grip + vec2(0.0, 30.0));
    harness.pause(Duration::from_millis(200));
    harness.touch(TouchPhase::End, grip + vec2(0.0, 30.0));
    harness.settle();
    assert!(harness.top_of("copy.back").is_some(), "the page stays");

    harness.tap_on("copy.back");
    harness.settle();
    assert_eq!(harness.top_of("sheet.handle"), raised);
    assert_eq!(harness.top_of("copy"), Some(scrolled));
}

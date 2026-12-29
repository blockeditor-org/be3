use super::*;

#[test]
fn another_menu_page_opened_as_one_leaves_its_sheet_leads_back_to_the_list_as_it_was() {
    let _root = crate::reactive::RootScope::new();
    let mut harness = PagedMenu::scrolled();
    let scrolled = harness.top_of("copy").expect("the list is there");
    harness.tap_on("move");
    harness.settle();
    harness.tap_on("move.back");
    harness.slid_past_half("move.back");
    // What shows of the row, beside the page.
    let row = harness.rect(harness.find("copy"));
    let at = pos2(row.left().max(0.0) + 20.0, row.center().y);
    harness.touch(TouchPhase::Start, at);
    harness.touch(TouchPhase::End, at);
    harness.settle();
    assert_eq!(harness.top_of("move.back"), None);
    assert!(
        harness.top_of("copy.back").is_some(),
        "the other page is open"
    );

    harness.tap_on("copy.back");
    harness.settle();
    assert_eq!(harness.top_of("copy"), Some(scrolled));
}

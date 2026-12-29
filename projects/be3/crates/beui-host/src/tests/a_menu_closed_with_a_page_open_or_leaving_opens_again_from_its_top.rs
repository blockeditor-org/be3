use super::*;

#[test]
fn a_menu_closed_with_a_page_open_or_leaving_opens_again_from_its_top() {
    let _root = crate::reactive::RootScope::new();
    for leaving in [false, true] {
        let mut harness = PagedMenu::open();
        let first = harness.top_of("first").expect("the list is there");
        PagedMenu::to_its_end(&mut harness);
        harness.tap_on("move");
        harness.settle();
        if leaving {
            harness.tap_on("move.back");
            harness.frame(Vec::new());
            assert!(harness.top_of("move.back").is_some(), "it slides");
        }
        harness.click(pos2(PagedMenu::SCREEN.x / 2.0, 4.0));
        harness.settle();
        assert_eq!(harness.top_of("sheet.handle"), None, "it closed");

        harness.tap_on("button");
        harness.settle();
        assert_eq!(harness.top_of("first"), Some(first), "leaving: {leaving}");
        assert_eq!(harness.top_of("move.back"), None, "leaving: {leaving}");
    }
}

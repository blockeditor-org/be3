use super::*;

#[test]
fn what_is_chosen_in_a_menu_page_leaves_it_up_as_the_sheet_goes() {
    let _root = crate::reactive::RootScope::new();
    let mut harness = PagedMenu::scrolled();
    harness.tap_on("move");
    harness.settle();
    let handle = harness.top_of("sheet.handle").expect("it is open");
    harness.tap_on("home");
    let mut lowered = 0;
    for _ in 0..200 {
        let Some(top) = harness.top_of("sheet.handle") else {
            break;
        };
        assert!(harness.top_of("home").is_some(), "the page shows still");
        lowered += usize::from(top > handle);
        harness.frame(Vec::new());
    }
    assert!(lowered > 3, "the sheet goes down with it");
    assert_eq!(harness.top_of("sheet.handle"), None);
}

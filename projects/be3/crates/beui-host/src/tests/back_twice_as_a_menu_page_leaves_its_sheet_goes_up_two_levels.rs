use super::*;

/// The second is the list's own, whether it is a key or the page's own way back, and the list is
/// scrolled as it was.
#[test]
fn back_twice_as_a_menu_page_leaves_its_sheet_goes_up_two_levels() {
    let _root = crate::reactive::RootScope::new();
    let escape = |harness: &mut Harness, _: &str| harness.key(Key::Escape, Modifiers::NONE);
    let left = |harness: &mut Harness, _: &str| harness.key(Key::ArrowLeft, Modifiers::NONE);
    let tapped = |harness: &mut Harness, page: &str| harness.tap_on(&format!("{page}.back"));
    let ways: [&dyn Fn(&mut Harness, &str); 3] = [&escape, &left, &tapped];
    for (way, back) in ways.into_iter().enumerate() {
        let mut harness = PagedMenu::scrolled();
        let scrolled = harness.top_of("move").expect("the list is there");
        for page in ["move", "more"] {
            harness.tap_on(page);
            harness.settle();
        }
        back(&mut harness, "more");
        harness.frame(Vec::new());
        assert!(
            harness.top_of("more.back").is_some(),
            "way {way}: it slides"
        );
        back(&mut harness, "more");
        harness.settle();
        assert_eq!(harness.top_of("more.back"), None, "way {way}");
        assert_eq!(harness.top_of("move.back"), None, "way {way}");
        assert_eq!(harness.top_of("move"), Some(scrolled), "way {way}");
    }

    let mut harness = PagedMenu::scrolled();
    harness.tap_on("move");
    harness.settle();
    escape(&mut harness, "move");
    harness.frame(Vec::new());
    escape(&mut harness, "move");
    harness.settle();
    assert_eq!(
        harness.top_of("sheet.handle"),
        None,
        "from the list it closes"
    );
}

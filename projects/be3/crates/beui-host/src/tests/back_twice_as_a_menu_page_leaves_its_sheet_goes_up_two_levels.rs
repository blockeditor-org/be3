use super::*;

/// The second is the list's own, and the list is scrolled as it was.
#[test]
fn back_twice_as_a_menu_page_leaves_its_sheet_goes_up_two_levels() {
    let _root = crate::reactive::RootScope::new();
    let escape = |harness: &mut Harness| harness.key(Key::Escape, Modifiers::NONE);
    let left = |harness: &mut Harness| harness.key(Key::ArrowLeft, Modifiers::NONE);
    let system = |harness: &mut Harness| {
        harness.frame(vec![Input::Back(beui::BackGesture::Invoked)]);
    };
    let ways: [&dyn Fn(&mut Harness); 3] = [&escape, &left, &system];
    for (way, back) in ways.into_iter().enumerate() {
        let mut harness = PagedMenu::scrolled();
        let scrolled = harness.top_of("move").expect("the list is there");
        for page in ["move", "more"] {
            harness.tap_on(page);
            harness.settle();
        }
        back(&mut harness);
        harness.frame(Vec::new());
        assert!(
            harness.top_of("more.back").is_some(),
            "way {way}: it slides"
        );
        back(&mut harness);
        harness.settle();
        assert_eq!(harness.top_of("more.back"), None, "way {way}");
        assert_eq!(harness.top_of("move.back"), None, "way {way}");
        assert_eq!(harness.top_of("move"), Some(scrolled), "way {way}");
    }

    let mut harness = PagedMenu::scrolled();
    harness.tap_on("move");
    harness.settle();
    escape(&mut harness);
    harness.frame(Vec::new());
    escape(&mut harness);
    harness.settle();
    assert_eq!(
        harness.top_of("sheet.handle"),
        None,
        "from the list it closes"
    );
}

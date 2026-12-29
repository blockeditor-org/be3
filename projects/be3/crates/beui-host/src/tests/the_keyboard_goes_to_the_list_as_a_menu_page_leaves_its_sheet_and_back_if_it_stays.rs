use super::*;

#[test]
fn the_keyboard_goes_to_the_list_as_a_menu_page_leaves_its_sheet_and_back_if_it_stays() {
    let _root = crate::reactive::RootScope::new();
    let mut harness = PagedMenu::scrolled();
    let focused = |harness: &Harness| harness.document().input().focused();
    harness.tap_on("move");
    harness.settle();
    harness.key(Key::ArrowDown, Modifiers::NONE);
    harness.settle();
    let second = harness.find("more");
    assert_eq!(focused(&harness), Some(second));

    harness.key(Key::Escape, Modifiers::NONE);
    harness.frame(Vec::new());
    assert!(harness.top_of("move.back").is_some(), "it slides");
    let row = harness.find("move");
    assert_eq!(focused(&harness), Some(row), "on the row that opened it");

    harness.key(Key::Enter, Modifiers::NONE);
    harness.settle();
    assert!(
        harness.top_of("move.back").is_some(),
        "Enter brings it back"
    );
    assert_eq!(
        focused(&harness),
        Some(second),
        "with the keyboard where it was"
    );
}

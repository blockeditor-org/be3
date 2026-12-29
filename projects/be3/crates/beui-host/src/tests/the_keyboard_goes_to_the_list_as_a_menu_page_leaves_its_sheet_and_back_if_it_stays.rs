use super::*;

/// While the page slides, no key picks anything of either: Enter would pick what one just backed
/// out of, and the row that opened it may lie below the sheet's edge until the sheet has risen.
#[test]
fn the_keyboard_goes_to_the_list_as_a_menu_page_leaves_its_sheet_and_back_if_it_stays() {
    let _root = crate::reactive::RootScope::new();
    let mut harness = PagedMenu::scrolled();
    let scrolled = harness.top_of("copy").expect("the list is there");
    let focused = |harness: &Harness| harness.document().input().focused();
    let leave = |harness: &mut Harness| {
        harness.key(Key::Escape, Modifiers::NONE);
        harness.frame(Vec::new());
        assert!(harness.top_of("copy.back").is_some(), "it slides");
        for key in [Key::Enter, Key::ArrowDown] {
            harness.key(key, Modifiers::NONE);
        }
        assert!(harness.top_of("copy.back").is_some(), "it still slides");
    };
    harness.tap_on("copy");
    harness.settle();
    harness.key(Key::ArrowDown, Modifiers::NONE);
    harness.settle();
    let drafts = harness.find("drafts");
    assert_eq!(focused(&harness), Some(drafts));

    leave(&mut harness);
    assert_ne!(focused(&harness), Some(drafts));
    let row = harness.rect(harness.find("copy"));
    let at = pos2(20.0, row.center().y);
    harness.touch(TouchPhase::Start, at);
    harness.touch(TouchPhase::End, at);
    harness.settle();
    assert!(
        harness.top_of("copy.back").is_some(),
        "a tap brings it back"
    );
    let drafts = harness.find("drafts");
    assert_eq!(focused(&harness), Some(drafts), "with the keyboard on it");

    leave(&mut harness);
    harness.settle();
    assert_eq!(harness.top_of("copy"), Some(scrolled));
    let row = harness.find("copy");
    assert_eq!(focused(&harness), Some(row), "on the row that opened it");
}

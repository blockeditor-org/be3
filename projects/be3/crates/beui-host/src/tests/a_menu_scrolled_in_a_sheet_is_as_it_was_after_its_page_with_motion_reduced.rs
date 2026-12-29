use super::*;
use crate::{PreferenceLayer, PreferenceSource};

#[test]
fn a_menu_scrolled_in_a_sheet_is_as_it_was_after_its_page_with_motion_reduced() {
    let _root = crate::reactive::RootScope::new();
    let mut harness = PagedMenu::scrolled();
    harness.context().preferences().set_layer(
        PreferenceSource::System,
        PreferenceLayer {
            motion: Some(Motion::Instant),
            ..PreferenceLayer::EMPTY
        },
    );
    harness.settle();
    let scrolled = harness.top_of("move").expect("the list is there");
    harness.tap_on("move");
    harness.settle();
    let handle = harness.rect(harness.find("sheet.handle"));
    let back = harness.rect(harness.find("move.back"));
    assert!(
        back.top() >= handle.bottom() && back.bottom() <= PagedMenu::SCREEN.y,
        "the page shows from its top: {handle:?}, {back:?}"
    );
    harness.tap_on("move.back");
    harness.settle();
    assert_eq!(harness.top_of("move"), Some(scrolled));
}

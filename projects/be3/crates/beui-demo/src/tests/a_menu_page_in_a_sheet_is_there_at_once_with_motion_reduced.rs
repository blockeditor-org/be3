use super::*;
use beui::{PreferenceLayer, PreferenceSource};

#[test]
fn a_menu_page_in_a_sheet_is_there_at_once_with_motion_reduced() {
    let mut test = menu_in_a_sheet();
    test.context().preferences().set_layer(
        PreferenceSource::System,
        PreferenceLayer {
            motion: Some(Motion::Instant),
            ..PreferenceLayer::EMPTY
        },
    );
    test.settle();
    let row = test.rect_of("demo.new.location").left();
    tap_on(&mut test, "demo.new.location");
    assert_eq!(test.rect_of("demo.new.location.back").left(), row);
    assert!(!test.shown("demo.new.location"));
    tap_on(&mut test, "demo.new.location.back");
    assert!(!test.shown("demo.new.location.back"));
    assert_eq!(test.rect_of("demo.new.location").left(), row);
}

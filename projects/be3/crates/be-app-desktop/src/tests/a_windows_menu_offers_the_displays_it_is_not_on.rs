use be_sdk_beui::beui::{PointerButton, pos2, vec2};

use super::*;

#[test]
fn a_windows_menu_offers_the_displays_it_is_not_on() {
    let left = Rect::from_min_size(pos2(0.0, 0.0), vec2(960.0, 640.0));
    let right = Rect::from_min_size(pos2(960.0, 160.0), vec2(640.0, 480.0));
    let mut fixture = Fixture::new();
    fixture.on_two_displays((left, 1.0), (right, 1.0));
    fixture.show_windows(&[host_window(1, true)]);
    let chips = |fixture: &Fixture| fixture.test.desk_rects_of("desktop.windows.1");
    assert!(
        matches!(chips(&fixture)[..], [chip] if left.contains_rect(chip)),
        "a window on the first display has its chip on that display's bar alone: {:?}",
        chips(&fixture)
    );

    fixture
        .test
        .click_with("desktop.windows.1", PointerButton::Secondary);
    fixture.settle();
    assert!(
        !fixture.test.shown("desktop.windows.1.display.0"),
        "the menu offers no move to the display the window is on"
    );
    assert!(fixture.test.shown("desktop.windows.1.display.1"));
    fixture
        .test
        .desk_snapshot("a_window_chips_menu_offers_the_other_display", 0);
}

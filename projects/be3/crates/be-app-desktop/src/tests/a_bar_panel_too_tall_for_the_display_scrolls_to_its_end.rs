use be_sdk_beui::beui::{Input, ScrollDelta, Vec2};

use super::*;

const SHORT: Vec2 = Vec2::new(1100.0, 220.0);

#[test]
fn a_bar_panel_too_tall_for_the_display_scrolls_to_its_end() {
    let mut fixture = Fixture::with_windows(&[1]);
    fixture.hear(0.45, false, SPEAKERS);
    fixture.test.set_size(SHORT);
    fixture.settle();
    fixture.bar_menu(STATUS_BAR, &["beside.ends", "beside.right.bottom"]);

    fixture.test.click("desktop.status");
    fixture.settle();
    let side = fixture.test.rect_of("desktop.bar.status");
    let quick = fixture.test.rect_of("desktop.quick");
    assert!(
        quick.top() >= 0.0 && quick.right() <= side.left() && quick.bottom() > SHORT.y,
        "Quick settings starts on the display, beside its bar, and is taller than there is room for: {quick:?} {side:?}"
    );

    fixture.test.hover(quick.min + Vec2::new(20.0, 20.0));
    let down = ScrollDelta::Pixels(Vec2::new(0.0, -1000.0));
    fixture.test.step(vec![Input::Scroll(down)]);
    fixture.settle();
    let quick = fixture.test.rect_of("desktop.quick");
    assert!(
        quick.top() < 0.0 && quick.bottom() <= SHORT.y,
        "and its end is reached by scrolling: {quick:?}"
    );
    fixture.test.snapshot("a_bar_panel_scrolled_to_its_end");
}

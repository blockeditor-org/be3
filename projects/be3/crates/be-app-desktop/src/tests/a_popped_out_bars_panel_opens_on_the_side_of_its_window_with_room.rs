use be_sdk_beui::beui::pos2;

use super::*;

const DISPLAY: Rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(960.0, 640.0));

#[test]
fn a_popped_out_bars_panel_opens_on_the_side_of_its_window_with_room() {
    let mut fixture = Fixture::new();
    fixture.report_screens(vec![monitor("left", DISPLAY, 1.0)]);
    fixture.test.show_on_displays(&[(DISPLAY, 1.0)]);
    fixture.settle();
    fixture.bar_menu(STATUS_BAR, &["window"]);

    fixture.test.click("desktop.status");
    fixture.settle();
    let bar = fixture.test.desk_rects_of("desktop.bar.status")[0];
    let quick = fixture.test.desk_rects_of("desktop.quick")[0];
    assert!(
        bar.top() > DISPLAY.center().y
            && DISPLAY.contains_rect(quick)
            && quick.bottom() <= bar.top(),
        "low on the display, the bar's window opens Quick settings above itself: {quick:?} {bar:?}"
    );
}

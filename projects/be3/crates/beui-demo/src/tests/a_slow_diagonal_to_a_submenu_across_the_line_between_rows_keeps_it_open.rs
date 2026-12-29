use super::heading_for_a_submenu_across_another_row_keeps_it_open::open_card_menu;
use super::*;
use beui::unstyled::SUBMENU_DELAY;
use beui_host::native::testing::Target;

/// Rows lie right on each other; the line between two groups of them is part of the row below it.
#[test]
fn a_slow_diagonal_to_a_submenu_across_the_line_between_rows_keeps_it_open() {
    let mut test = alone(WIDE, Page::Menus);
    open_card_menu(&mut test);
    test.hover("demo.menu.export");
    test.pause(SUBMENU_DELAY * 2);

    let export = test.rect_of("demo.menu.export");
    let png = test.rect_of("demo.menu.export.png");
    // From near the row's end, so that the path is still beside it as it leaves the row.
    let from = pos2(export.right() - 60.0, export.center().y);
    let to = pos2(png.left() + 10.0, png.center().y);
    let mut crossed = false;
    for step in 1..=40 {
        let at = from + (to - from) * (step as f32 / 40.0);
        test.hover(Target::point(at));
        crossed |= at.y > export.bottom() && at.x < export.right();
        assert!(
            test.shown("demo.menu.export.png"),
            "a slow path across the line above Delete still heads for Export's submenu"
        );
    }
    assert!(crossed, "the path crosses the line beside the submenu");
    test.pause(SUBMENU_DELAY * 4);
    assert!(focused(&test, "demo.menu.export.png"));
}

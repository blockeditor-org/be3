use super::*;
use beui_host::native::testing::Target;

/// The dock is shown as each drop would leave it, panes, rows of tabs and titles, and nothing says
/// so in words.
#[test]
fn a_page_carried_over_another_shows_the_dock_as_each_drop_would_leave_it() {
    let mut test = demo(WIDE);
    open_beside(&mut test, Page::Buttons);
    open_beside(&mut test, Page::Text);
    let close = format!("dock.tab.{}.close", tab(Page::Docking));
    let from = test.rect_of(&close).center() - Vec2::new(50.0, 0.0);
    let onto = format!("dock.tab.{}.close", tab(Page::Buttons));
    let onto = test.rect_of(&onto).center() - Vec2::new(40.0, 0.0);
    test.settle();
    test.down(Target::point(from), beui::PointerButton::Primary);
    let middle = WIDE.y * 0.6;
    test.frame(vec![Input::PointerMoved(pos2(WIDE.x - 100.0, middle))]);
    for _ in 0..4 {
        test.advance(Duration::from_millis(16));
        test.frame(Vec::new());
    }
    test.snapshot("docking_inside_the_tab_shown_midway");
    let over = |test: &mut DocumentTest, to: Pos2, name: &str| {
        test.hover(Target::point(to));
        test.settle();
        test.snapshot(name);
    };
    let inside = pos2(WIDE.x - 100.0, middle);
    over(&mut test, inside, "docking_inside_the_tab_shown");
    let below = pos2(WIDE.x * 0.6, WIDE.y - 170.0);
    over(&mut test, below, "docking_inside_the_tab_shown_below");
    let beside = pos2(WIDE.x - 10.0, middle);
    over(&mut test, beside, "docking_beside_all_tabs");
    let page = pos2(WIDE.x * 0.6, middle * 0.8);
    over(&mut test, page, "docking_into_the_tab_shown");
    over(&mut test, onto, "docking_into_another_tab");
}

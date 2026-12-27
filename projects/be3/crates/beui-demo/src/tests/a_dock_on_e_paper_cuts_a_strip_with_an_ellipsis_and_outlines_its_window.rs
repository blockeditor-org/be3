use super::*;
use beui::PointerButton;
use beui_host::native::testing::Target;

#[test]
fn a_dock_on_e_paper_cuts_a_strip_with_an_ellipsis_and_outlines_its_window() {
    let mut test = demo_in(WIDE, beui::ThemeKind::EPaper);
    for page in [
        Page::Buttons,
        Page::Text,
        Page::Pickers,
        Page::Docking,
        Page::NestedDocks,
        Page::DockBars,
        Page::Inputs,
        Page::WindowManager,
        Page::Themes,
    ] {
        open_beside(&mut test, page);
    }
    let close = format!("dock.tab.{}.close", tab(Page::Themes));
    let shown = Target::point(test.rect_of(&close).center() - Vec2::new(40.0, 0.0));
    test.click_with(shown, PointerButton::Secondary);
    test.frame(Vec::new());
    test.click(Target::text("Pop out into a window"));
    test.settle();
    assert!(
        test.shown("dock.pages.all-tabs"),
        "more tabs than fit have a menu of them all"
    );
    test.snapshot("a_dock_on_e_paper_cuts_a_strip_with_an_ellipsis_and_outlines_its_window");
}

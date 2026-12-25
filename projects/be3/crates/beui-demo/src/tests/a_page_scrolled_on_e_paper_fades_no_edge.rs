use super::*;

const WINDOW: Vec2 = Vec2::new(420.0, 360.0);

#[test]
fn a_page_scrolled_on_e_paper_fades_no_edge() {
    let mut test = demo_in(WINDOW, beui::ThemeKind::EPaper);
    open(&mut test, Page::Buttons);
    test.scroll(over_the_page(WINDOW), Vec2::new(0.0, 120.0));
    test.settle();
    test.snapshot("a_page_scrolled_on_e_paper_fades_no_edge");
}

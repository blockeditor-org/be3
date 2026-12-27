use super::*;
use beui::PointerButton;

/// The drag as a person sees it, thirty frames a second: into the tab shown, beside all tabs, onto
/// the middle of the page, into another tab, and let go beside the page.
#[test]
fn a_page_carried_from_place_to_place_springs_the_dock_between_them() {
    let mut test = demo(WIDE);
    open_beside(&mut test, Page::Buttons);
    open_beside(&mut test, Page::Text);
    let label = |test: &DocumentTest, page: Page| {
        test.rect_of(&format!("dock.tab.{}.close", tab(page)))
            .center()
            - Vec2::new(45.0, 0.0)
    };
    let middle = WIDE.y * 0.6;
    let inside = pos2(WIDE.x - 150.0, middle);
    let mut at = label(&test, Page::Docking);
    let way = [
        inside,
        pos2(WIDE.x - 8.0, middle),
        pos2(WIDE.x * 0.62, middle * 0.8),
        label(&test, Page::Buttons),
        inside,
    ];
    let step = |test: &mut DocumentTest, inputs: Vec<Input>| {
        test.advance(Duration::from_millis(33));
        test.frame(inputs);
        test.record();
    };
    test.down(at, PointerButton::Primary);
    for to in way {
        for part in 1..=6 {
            let on = at + (to - at) * (part as f32 / 6.0);
            step(&mut test, vec![Input::PointerMoved(on)]);
        }
        at = to;
        for _ in 0..11 {
            step(&mut test, Vec::new());
        }
    }
    test.up(at, PointerButton::Primary);
    for _ in 0..12 {
        step(&mut test, Vec::new());
    }
    test.settle();
    test.record();
    test.snapshot("a_page_carried_from_place_to_place_springs_the_dock_between_them");
}

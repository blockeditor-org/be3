use super::*;

#[test]
fn a_popover_without_a_button_opens_over_what_it_is_given() {
    let mut test = alone(Vec2::new(900.0, 700.0), Page::Overlays);
    reveal(&mut test, "demo.held-popover");
    test.click(test.rect_of("demo.held-popover").center());
    test.settle();
    test.snapshot("a_popover_without_a_button");
    press_key(&mut test, beui::Key::Escape);
    test.settle();
}

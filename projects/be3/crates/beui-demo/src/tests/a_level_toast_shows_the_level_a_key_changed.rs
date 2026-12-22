use super::*;

#[test]
fn a_level_toast_shows_the_level_a_key_changed() {
    let mut test = alone(Vec2::new(900.0, 700.0), Page::Overlays);
    reveal(&mut test, "demo.level");
    test.click(test.rect_of("demo.level.up").center());
    test.snapshot("a_level_toast");
}

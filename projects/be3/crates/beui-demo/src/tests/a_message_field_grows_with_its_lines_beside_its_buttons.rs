use super::*;

#[test]
fn a_message_field_grows_with_its_lines_beside_its_buttons() {
    let mut test = alone(WIDE, Page::Inputs);
    reveal(&mut test, "demo.message");
    let one = test.rect_of("demo.message").height();
    test.click("demo.message");
    test.type_text("Milk");
    test.key(Key::Enter, Modifiers::SHIFT);
    test.type_text("Bread");
    test.settle();
    assert!(test.rect_of("demo.message").height() > one);
    test.snapshot("a_message_field_grows_with_its_lines_beside_its_buttons");
}

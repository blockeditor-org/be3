use super::*;

#[test]
fn pressable_content_fills_on_hover_and_opens_on_a_press() {
    let mut test = alone(WIDE, Page::Buttons);
    reveal(&mut test, "demo.pressable");
    test.click("demo.pressable");
    test.frame(Vec::new());
    test.hover("demo.pressable");
    test.frame(Vec::new());
    assert!(
        test.document()
            .find_test_id("demo.pressable.opened")
            .is_some(),
        "a press opens what the row shows"
    );
    test.snapshot("pressable_content_fills_on_hover_and_opens_on_a_press");
}

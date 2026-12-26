use super::*;

#[test]
fn the_back_button_sample_goes_back_with_the_system() {
    let mut test = demo(WIDE);
    open(&mut test, Page::Buttons);
    reveal(&mut test, "buttons.album");
    test.click("buttons.album");
    test.settle();
    test.snapshot("a_page_led_back_from_by_a_back_button");
    test.back();
    test.settle();
    assert!(
        !test.shown("buttons.back") && test.shown("buttons.album"),
        "the system's back does what the button does"
    );
}

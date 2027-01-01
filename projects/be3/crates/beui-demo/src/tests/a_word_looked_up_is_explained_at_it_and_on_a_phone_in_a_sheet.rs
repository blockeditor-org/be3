use super::*;
use beui::{PointerButton, TouchPhase};
use beui_host::native::testing::Target;

#[test]
fn a_word_looked_up_is_explained_at_it_and_on_a_phone_in_a_sheet() {
    let mut test = alone(WIDE, Page::Text);
    reveal(&mut test, "demo.look-up");
    let text = test.rect_of("demo.look-up");
    let word = pos2(text.left() + 100.0, text.center().y);
    for button in [
        PointerButton::Primary,
        PointerButton::Primary,
        PointerButton::Secondary,
    ] {
        test.click_with(word, button);
    }
    test.settle();
    test.click(Target::text("\"Look Up\""));
    test.settle();
    test.snapshot("a_word_looked_up");

    let mut test = alone(PHONE, Page::Text);
    reveal(&mut test, "demo.look-up");
    let text = test.rect_of("demo.look-up");
    let word = pos2(text.left() + 100.0, text.top() + 8.0);
    touch(&mut test, TouchPhase::Start, word);
    test.advance(Duration::from_millis(600));
    settle(&mut test);
    touch(&mut test, TouchPhase::End, word);
    settle(&mut test);
    let item = text_center(&test, "Look Up");
    touch(&mut test, TouchPhase::Start, item);
    touch(&mut test, TouchPhase::End, item);
    settle(&mut test);
    test.snapshot("a_word_looked_up_on_a_phone");
}

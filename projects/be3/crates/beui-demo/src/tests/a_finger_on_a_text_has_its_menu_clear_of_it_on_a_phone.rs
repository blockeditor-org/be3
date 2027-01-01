use super::*;
use beui::TouchPhase;

/// At the caret of a field, and at a word held in a document.
#[test]
fn a_finger_on_a_text_has_its_menu_clear_of_it_on_a_phone() {
    let mut test = alone(PHONE, Page::Inputs);
    reveal(&mut test, "demo.sign_in.email");
    settle(&mut test);
    for _ in 0..2 {
        tap_on(&mut test, "demo.sign_in.email");
        test.advance(Duration::from_millis(500));
        settle(&mut test);
    }
    test.snapshot("text_menu_at_a_caret_phone");

    let mut test = alone(PHONE, Page::Editor);
    settle(&mut test);
    let editor = test.rect_of("demo.markdown-editor");
    let at = pos2(editor.left() + 130.0, editor.top() + 96.0);
    touch(&mut test, TouchPhase::Start, at);
    test.advance(Duration::from_millis(600));
    settle(&mut test);
    touch(&mut test, TouchPhase::End, at);
    settle(&mut test);
    test.snapshot("text_menu_at_a_word_phone");
}

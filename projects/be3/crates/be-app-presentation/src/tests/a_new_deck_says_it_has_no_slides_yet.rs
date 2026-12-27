use super::*;

#[test]
fn a_new_deck_says_it_has_no_slides_yet() {
    let (mut test, _editor) = editor(0);
    test.settle();
    test.snapshot("a_new_deck_says_it_has_no_slides_yet");
}

use super::*;

#[test]
fn a_text_given_the_keyboard_shows_a_picture_it_starts_with_and_not_its_line() {
    let (mut editor, line) = linking(picture([360, 240]));
    peer_delete(&mut editor, 0..line.start);
    editor.run();
    let link = text(&editor)[..line.len()].to_owned();
    // A caret in it is one of a line whose text shows over the picture.
    let source = |editor: &BeuiTest<TextRoot>| {
        let selected = area(editor).selection_ranges();
        selected[0].is_empty()
    };
    editor.key(Key::ArrowRight, Modifiers::NONE);
    editor.run();
    assert!(!source(&editor), "the first key selects it");
    editor.key(Key::C, Modifiers::CTRL);
    assert_eq!(editor.take_copied_text(), [link]);
    editor.key(Key::ArrowLeft, Modifiers::NONE);
    editor.run();
    assert!(source(&editor));
}

use super::*;

#[test]
fn a_text_given_the_keyboard_shows_a_picture_it_starts_with_and_not_its_line() {
    let (mut editor, line) = linking(picture([360, 240]));
    peer_delete(&mut editor, 0..line.start);
    editor.run();
    let top = |editor: &BeuiTest<TextRoot>| {
        let shown = shown_block(editor).expect("the picture is placed");
        shown.rect.min.y
    };
    let alone = top(&editor);
    let link = text(&editor)[..line.len()].to_owned();
    let source = |editor: &BeuiTest<TextRoot>| top(editor) > alone + 15.0;
    assert!(alone < 40.0, "{alone}: no line shows above it");

    editor.key(Key::ArrowRight, Modifiers::NONE);
    editor.run();
    assert!(!source(&editor), "the first key selects it");
    editor.key(Key::C, Modifiers::CTRL);
    assert_eq!(editor.take_copied_text(), [link]);
    editor.key(Key::ArrowLeft, Modifiers::NONE);
    editor.run();
    assert!(source(&editor));
}

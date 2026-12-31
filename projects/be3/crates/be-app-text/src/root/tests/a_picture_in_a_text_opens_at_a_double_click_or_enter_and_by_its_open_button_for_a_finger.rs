use super::*;

#[test]
fn a_picture_in_a_text_opens_at_a_double_click_or_enter_and_by_its_open_button_for_a_finger() {
    let opened = |editor: &mut BeuiTest<TextRoot>| {
        let opens = editor.take_opens();
        opens.iter().map(|open| open.block_id).collect::<Vec<_>>()
    };
    let (mut editor, _) = linking(picture([360, 240]));
    editor.run();
    editor.click("text.embed.0");
    editor.run();
    assert_eq!(
        opened(&mut editor),
        Vec::<Uuid>::new(),
        "a click selects it"
    );
    assert!(!editor.shown("text.embed.0.open"), "for a finger alone");
    editor.key(Key::Enter, Modifiers::NONE);
    assert_eq!(opened(&mut editor), [LINKED]);
    let before = text(&editor);
    editor.double_click("text.embed.0");
    assert_eq!(opened(&mut editor), [LINKED]);
    assert_eq!(text(&editor), before);

    let (editor, _) = linking(picture([360, 240]));
    let mut editor = editor.with_size(Vec2::new(411.0, 760.0)).on_phone();
    editor.run();
    editor.tap("text.embed.0");
    editor.run();
    assert_eq!(opened(&mut editor), Vec::<Uuid>::new());
    editor.snapshot("a_picture_in_a_text_tapped_on_a_phone");
    editor.tap("text.embed.0.open");
    assert_eq!(opened(&mut editor), [LINKED]);
}

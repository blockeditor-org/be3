use be_sdk_beui::Preferences;
use be_sdk_beui::beui::styled::ThemeKind;

use super::*;

#[test]
fn a_picture_in_a_text_shows_alone_and_its_line_while_the_caret_is_in_it() {
    let (mut editor, line) = linking(picture([360, 240]));
    editor.run();
    let shown = |editor: &BeuiTest<TextRoot>| shown_block(editor).expect("the picture is placed");
    let alone = shown(&editor);
    assert_eq!(alone.mode, ChildMode::Preview);
    assert_eq!(
        alone.rect.size(),
        Vec2::new(360.0, 240.0),
        "it is as large as it is before anything is drawn"
    );
    editor.snapshot("a_picture_in_a_text_shows_alone");

    editor.click("text.surface");
    editor.key(Key::Home, Modifiers::CTRL);
    editor.run();
    let above = shown(&editor).rect;
    editor.key(Key::ArrowDown, Modifiers::NONE);
    editor.run();
    assert_eq!(shown(&editor).rect, above, "the caret stops at it");
    editor.key(Key::ArrowRight, Modifiers::NONE);
    editor.run();
    let within = shown(&editor).rect;
    assert!(
        within.min.y > above.min.y + 15.0,
        "{within:?} after {above:?}"
    );
    editor.snapshot("a_picture_in_a_text_with_the_caret_in_its_line");

    editor.click("text.embed.0");
    editor.run();
    assert_eq!(shown(&editor).rect, above);
    editor.snapshot("a_picture_in_a_text_that_is_selected");
    editor.key(Key::C, Modifiers::CTRL);
    let copied = text(&editor)[line].to_owned();
    assert_eq!(editor.take_copied_text(), [copied]);
    editor.key(Key::Delete, Modifiers::NONE);
    assert_eq!(text(&editor), "above\n\nbelow\n");

    let (mut editor, _) = linking(picture([360, 240]));
    editor.set_preferences(Preferences {
        theme: ThemeKind::EPaper,
        ..Preferences::default()
    });
    editor.run();
    editor.click("text.embed.0");
    editor.run();
    editor.snapshot("a_picture_in_a_text_that_is_selected_on_e_paper");

    let (editor, _) = linking(picture([3600, 1200]));
    let mut editor = editor.with_size(Vec2::new(411.0, 760.0)).on_phone();
    editor.run();
    let narrow = shown(&editor).rect;
    assert!(narrow.width() > 300.0 && narrow.max.x < 411.0, "{narrow:?}");
    assert!((narrow.width() / narrow.height() - 3.0).abs() < 0.05);
}

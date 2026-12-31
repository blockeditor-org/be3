use std::time::Duration;

use be_sdk_beui::Preferences;
use be_sdk_beui::beui::styled::ThemeKind;

use super::*;

#[test]
fn a_picture_in_a_text_shows_alone_and_its_line_over_it_while_the_caret_is_in_it() {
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
    assert_eq!(shown(&editor).rect, above, "nor by its line over it");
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

    // A line that is higher than the block lies over what follows it, and has what is pressed there.
    let (editor, line) = linking(picture([12, 8]));
    let mut editor = editor.with_size(Vec2::new(130.0, 300.0));
    editor.run();
    let low = shown(&editor).rect;
    assert!((20.0..30.0).contains(&low.height()), "a line high: {low:?}");
    let below = editor.rect_of("text.surface").min
        + carets(&mut editor)[line.end + 1]
            .expect("it is laid out")
            .center()
            .to_vec2();
    let selected = |editor: &BeuiTest<TextRoot>| area(editor).selection_ranges();
    area(&editor).select(line.start..line.start);
    editor.run();
    editor.snapshot("a_low_picture_in_a_text_with_the_caret_in_its_line");
    editor.click(below);
    editor.run();
    let [caret] = &selected(&editor)[..] else {
        panic!("one caret");
    };
    assert!(line.contains(&caret.start), "{caret:?} in {line:?}");
    assert_eq!(shown(&editor).rect, low);
    editor.key(Key::Home, Modifiers::CTRL);
    editor.pause(Duration::from_secs(1));
    editor.click(below);
    editor.run();
    assert_eq!(selected(&editor), [line.end + 1..line.end + 1]);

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

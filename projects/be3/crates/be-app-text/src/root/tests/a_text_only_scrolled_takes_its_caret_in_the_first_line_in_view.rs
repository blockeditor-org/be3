use super::*;
use beui::Vec2;

/// A text read on some way and never clicked has its caret where the person looks as it is given the
/// keyboard, and again each time they read on. One that they placed stays where it is.
#[test]
fn a_text_only_scrolled_takes_its_caret_in_the_first_line_in_view() {
    let lines = (1..=120)
        .map(|line| format!("Line {line}\n"))
        .collect::<String>();
    let mut editor = editor(&lines);
    let read_on = |editor: &mut BeuiTest<TextRoot>, by: f32| {
        editor.blur();
        editor.scroll("text.surface", Vec2::new(0.0, by));
        editor.focus();
        editor.run();
    };
    let line_of = |editor: &BeuiTest<TextRoot>, letter: &str| {
        let text = text(editor);
        let at = text.find(letter).expect("typed");
        text[at..].lines().next().unwrap_or_default().to_owned()
    };
    read_on(&mut editor, 900.0);
    editor.snapshot("a_text_only_scrolled_takes_its_caret_in_the_first_line_in_view");
    read_on(&mut editor, 600.0);
    editor.type_text("a");
    assert_eq!(line_of(&editor, "a"), "aLine 66", "the first line in view");
    read_on(&mut editor, 600.0);
    editor.type_text("b");
    assert_eq!(
        line_of(&editor, "a"),
        "abLine 66",
        "where they typed before"
    );
}

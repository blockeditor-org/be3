use super::*;

#[test]
fn the_caret_stands_by_a_dash_until_its_space_is_typed() {
    let caret = |editor: &BeuiTest<TextRoot>| {
        let ime = editor.window().ime.as_ref();
        ime.expect("the text has the keyboard").cursor.min.x
    };
    let mut editor = editor("- one\n- ");
    editor.click("text.surface");
    editor.key(Key::End, Modifiers::CTRL);
    let spaced = caret(&editor);
    editor.key(Key::Backspace, Modifiers::NONE);
    let beside = caret(&editor);
    assert_eq!(text(&editor), "- one\n-");
    assert!(
        beside < spaced - 4.0,
        "taking the space back moves the caret to the dash: {spaced} then {beside}"
    );
    editor.snapshot("the_caret_stands_by_a_dash_until_its_space_is_typed");
    editor.type_text(" ");
    assert_eq!(caret(&editor), spaced);
}

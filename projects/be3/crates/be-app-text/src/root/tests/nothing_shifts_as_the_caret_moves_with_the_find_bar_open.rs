use super::*;

#[test]
fn nothing_shifts_as_the_caret_moves_with_the_find_bar_open() {
    let (mut editor, text) = every_line_shown(false);
    editor.click("text.surface");
    editor.key(Key::F, Modifiers::CTRL);
    editor.type_text("item");
    editor.run();
    let mut shifts = shifts(&mut editor, &text);
    by_mouse(&mut editor, &mut shifts);
    shifts.none();
}

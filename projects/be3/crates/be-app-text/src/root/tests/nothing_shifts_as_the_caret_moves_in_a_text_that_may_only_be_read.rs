use super::*;

#[test]
fn nothing_shifts_as_the_caret_moves_in_a_text_that_may_only_be_read() {
    let (mut editor, text) = every_line_shown(false);
    editor.host().set_editable(false);
    editor.run();
    let mut shifts = shifts(&mut editor, &text);
    by_mouse(&mut editor, &mut shifts);
    shifts.none();
}

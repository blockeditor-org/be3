use super::*;

#[test]
fn moving_the_caret_with_a_finger_shifts_nothing() {
    let (mut editor, text) = every_line_shown(true);
    let mut shifts = shifts(&mut editor, &text);
    for line in lines(&text) {
        let at = shifts.rest.carets[line.end].expect("it is laid out");
        let on = editor.rect_of("text.surface").min + at.center().to_vec2();
        editor.tap(on);
        shifts.look(&mut editor, &format!("a tap on {line:?}"));
        editor.tap(on);
        shifts.look(&mut editor, &format!("another on {line:?}"));
        area(&editor).select(line.start..line.start);
        shifts.look(&mut editor, &format!("the caret put at {}", line.start));
    }
    for block in shifts.rest.blocks.clone() {
        editor.tap(block.center());
        shifts.look(&mut editor, &format!("a tap on the block at {block:?}"));
    }
    shifts.none();
}

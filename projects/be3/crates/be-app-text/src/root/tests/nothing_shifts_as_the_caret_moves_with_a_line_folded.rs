use super::*;

#[test]
fn nothing_shifts_as_the_caret_moves_with_a_line_folded() {
    let (mut editor, text) = every_line_shown(false);
    let (folds, hidden) = ("\n## Folded", "\nhidden");
    let end = text.len();
    let text = format!("{text}{folds}{hidden}\n# After\nmore");
    peer_insert(&mut editor, end, &text[end..]);
    editor.run();
    editor.click("text.surface");
    area(&editor).select(end + 1..end + 1);
    let fold = Modifiers {
        shift: true,
        ..Modifiers::CTRL
    };
    editor.key(Key::BracketLeft, fold);
    let mut shifts = shifts(&mut editor, &text);
    let hides = end + folds.len() + 1;
    assert_eq!(shifts.rest.carets[hides], None, "it is folded");
    by_mouse(&mut editor, &mut shifts);
    shifts.none();
}

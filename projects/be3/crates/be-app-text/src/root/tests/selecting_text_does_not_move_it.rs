use super::*;
const SHOWN: &str = "one two\tthree `a b\tc`  end  \nnext\r line\n";

#[test]
fn selecting_text_does_not_move_it() {
    let mut editor = editor(SHOWN);
    editor.click("text.surface");
    let before = carets(&mut editor);
    assert!(before.iter().all(Option::is_some), "every byte has a caret");

    for range in [0..SHOWN.len(), 3..20, 25..33] {
        area(&editor).select(range.clone());
        editor.run();
        assert_eq!(
            carets(&mut editor),
            before,
            "selecting {range:?} moves no caret position"
        );
    }
}

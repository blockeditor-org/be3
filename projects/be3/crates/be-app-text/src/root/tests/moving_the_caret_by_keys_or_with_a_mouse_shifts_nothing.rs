use super::*;

#[test]
fn moving_the_caret_by_keys_or_with_a_mouse_shifts_nothing() {
    let (mut editor, text) = every_line_shown(false);
    let mut shifts = shifts(&mut editor, &text);
    editor.click("text.surface");
    shifts.look(&mut editor, "a click");
    editor.key(Key::Home, Modifiers::CTRL);
    let selected = |editor: &BeuiTest<TextRoot>| area(editor).selection_ranges();
    // Into the text of a block from its end, and back through all of it.
    for (key, end) in [(Key::ArrowRight, text.len()), (Key::ArrowLeft, 0)] {
        loop {
            let before = selected(&editor);
            editor.key(key, Modifiers::NONE);
            if selected(&editor) == before {
                break;
            }
            let by = format!("{key:?} to {:?}", selected(&editor));
            shifts.look(&mut editor, &by);
        }
        assert_eq!(selected(&editor), [end..end]);
    }
    for modifiers in [Modifiers::NONE, Modifiers::SHIFT] {
        editor.key(Key::End, Modifiers::CTRL);
        for _ in 0..80 {
            editor.key(Key::ArrowUp, modifiers);
            let by = format!("up to {:?}", selected(&editor));
            shifts.look(&mut editor, &by);
        }
        assert_eq!(selected(&editor)[0].start, 0);
    }
    for line in lines(&text) {
        area(&editor).select(line.start..line.start);
        shifts.look(&mut editor, &format!("the caret put at {}", line.start));
        others(&mut editor, &[(6, line.start, line.end)]);
        shifts.look(&mut editor, &format!("another's at {line:?}"));
        let at = shifts.rest.carets[line.start].expect("it is laid out");
        let on = editor.rect_of("text.surface").min + at.center().to_vec2();
        editor.hover(on);
        shifts.look(&mut editor, &format!("the pointer over {line:?}"));
        editor.click(on);
        shifts.look(&mut editor, &format!("a click on {line:?}"));
    }
    editor.key(Key::A, Modifiers::CTRL);
    shifts.look(&mut editor, "all of it selected");
    shifts.none();
}

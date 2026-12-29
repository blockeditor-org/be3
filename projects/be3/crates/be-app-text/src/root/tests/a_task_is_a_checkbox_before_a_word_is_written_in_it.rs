use super::*;

#[test]
fn a_task_is_a_checkbox_before_a_word_is_written_in_it() {
    let mut editor = editor("- [ ] milk");
    editor.click("text.surface");
    editor.key(Key::End, Modifiers::CTRL);
    editor.type_text("\n");
    editor.run();
    assert_eq!(text(&editor), "- [ ] milk\n- [ ] ");
    assert!(editor.shown("text.checkbox.1"));

    editor.key(Key::Backspace, Modifiers::NONE);
    assert!(
        !editor.shown("text.checkbox.1"),
        "without its space it is no task yet"
    );
    editor.type_text(" ");
    assert!(editor.shown("text.checkbox.1"));
    editor.snapshot("a_task_is_a_checkbox_before_a_word_is_written_in_it");
}

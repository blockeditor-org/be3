use super::*;

#[test]
fn an_empty_text_says_to_start_writing() {
    let mut editor = editor("");
    editor.click("text.surface");
    editor.run();
    editor.snapshot("an_empty_text_says_to_start_writing");
    assert_eq!(text(&editor), "");

    editor.type_text("a");
    editor.run();
    assert_eq!(text(&editor), "a");
    editor.snapshot("an_empty_text_says_to_start_writing_no_more");
}

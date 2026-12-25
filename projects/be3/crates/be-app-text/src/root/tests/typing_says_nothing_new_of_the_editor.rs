use super::{editor, text};
use be_sdk_test::prelude::*;

#[test]
fn typing_says_nothing_new_of_the_editor() {
    let mut editor = editor("one");
    editor.click("text.surface");
    // The first change gives it something to undo, which its menu says.
    editor.type_text(" ");
    editor.settle();
    assert!(editor.take_reported() > 0, "it said what it is and offers");

    editor.type_text("two three");
    editor.settle();

    assert_eq!(text(&editor), "one two three");
    assert_eq!(
        editor.take_reported(),
        0,
        "a keystroke sends the host neither its state nor its views' again"
    );
}

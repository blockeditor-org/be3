use super::*;

/// The text is gone while its bytes show: a focus asked for it then would open a phone's keyboard
/// once it is back.
#[test]
fn leaving_the_text_for_its_bytes_closes_the_find_bar_and_asks_for_no_focus() {
    let mut editor = editor("hello").with_top_bar(false);
    editor.click("text.surface");
    editor.key(Key::F, Modifiers::CTRL);
    editor.type_text("e");
    editor.pick_menu("text.hex");
    editor.run();
    editor.pick_menu("text.hex");
    editor.run();
    editor.type_text("!");
    assert_eq!(text(&editor), "hello");
}

use super::*;

/// Each letter lays the whole line out anew, as a row and as drawn text: were what was laid out
/// before kept by its number, a letter typed in a line of 1,600 would cost 100 KB for good.
#[cfg(target_arch = "wasm32")]
#[test]
fn typing_on_a_long_line_keeps_no_copies_of_it() {
    const MOST: usize = 12 << 20;
    let mut editor = editor(&"word ".repeat(320));
    editor.click("text.surface");
    let held = || core::arch::wasm32::memory_size(0) << 16;
    let mut type_letters = |count: usize| {
        for letter in "word ".chars().cycle().take(count) {
            editor.type_text(&letter.to_string());
            editor.run();
        }
        held()
    };
    let before = type_letters(50);
    let grown = type_letters(300) - before;
    assert!(grown < MOST, "300 letters more took {grown} bytes");
}

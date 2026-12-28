use be_sdk_beui::BlockQuery;

use super::*;

/// Whose they are is read from the roots: a listing of them that fails says why, rather than
/// loading for ever.
#[test]
fn settings_whose_owner_cannot_be_read_say_why() {
    let mut editor = editor();
    editor
        .host()
        .fail_blocks(BlockQuery::Roots, "Offline".to_owned());
    editor.settle();
    assert_eq!(editor.label("editor.failed"), "Offline Try again");
    editor.click("editor.try-again");
    assert_eq!(editor.take_tries_again(), 1);
    assert!(!editor.shown("editor.loading"));
}

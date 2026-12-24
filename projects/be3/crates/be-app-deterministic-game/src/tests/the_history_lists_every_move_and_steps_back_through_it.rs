use be_sdk_beui::beui::{Key, Modifiers};

use super::*;

#[test]
fn the_history_lists_every_move_and_steps_back_through_it() {
    let actions = played(TIC_TAC_TOE, &[(ACCOUNT, "b2"), (OPPONENT, "a3")]);
    let mut editor = editor_after(TIC_TAC_TOE.to_vec(), actions.clone());

    assert_eq!(editor.label("game.history.0.0"), "b2");
    assert_eq!(editor.label("game.history.0.1"), "a3");

    editor.click("game.history.0.0");

    editor.snapshot("the_history_steps_back_to_the_first_move");
    editor.click("game.tile.2.2");
    assert_eq!(moves(&editor).len(), actions.len());

    editor.click("game.history.next");

    editor.click("game.tile.2.2");
    assert_eq!(moves(&editor).len(), actions.len() + 1);
    assert_eq!(editor.label("game.history.1.0"), "c1");

    // The moves are one Tab stop, walked by the arrow keys: across a row, and down a column.
    let focused = |editor: &BeuiTest<DeterministicGameRoot>, test_id: &str| {
        let document = editor.document();
        document.input().focused() == document.find_test_id(test_id)
    };
    editor.click("game.history.0.1");
    editor.key(Key::ArrowLeft, Modifiers::NONE);
    assert!(focused(&editor, "game.history.0.0"));
    editor.key(Key::ArrowDown, Modifiers::NONE);
    assert!(focused(&editor, "game.history.1.0"));
    editor.key(Key::Tab, Modifiers::NONE);
    assert!(!focused(&editor, "game.history.1.0") && !focused(&editor, "game.history.0.1"));
    editor.key(Key::Tab, Modifiers::SHIFT);
    editor.key(Key::Home, Modifiers::NONE);
    editor.key(Key::Enter, Modifiers::NONE);
    editor.click("game.tile.0.0");
    assert_eq!(
        moves(&editor).len(),
        actions.len() + 1,
        "Enter stepped the board back to the first move"
    );
}

use super::*;

#[test]
fn a_click_on_the_board_leaves_the_arrows_to_the_moves() {
    let actions = played(TIC_TAC_TOE, &[(ACCOUNT, "b2"), (OPPONENT, "a3")]);
    let mut editor = editor_after(TIC_TAC_TOE.to_vec(), actions.clone());
    let board = editor.rect_of("game.board");

    editor.click("game.tile.1.1");
    editor.key(Key::ArrowLeft, Modifiers::NONE);
    assert_eq!(editor.rect_of("game.board"), board, "Left pans nothing");
    editor.click("game.tile.2.2");
    assert_eq!(
        moves(&editor).len(),
        actions.len(),
        "it stepped back a move, where none is played"
    );
    editor.key(Key::End, Modifiers::NONE);
    editor.key(Key::Plus, Modifiers::NONE);
    editor.settle();
    let zoomed = editor.rect_of("game.board");
    assert!(
        zoomed.width() > board.width() * 1.2,
        "and what the moves have no use for is the camera's: {zoomed:?}"
    );
}

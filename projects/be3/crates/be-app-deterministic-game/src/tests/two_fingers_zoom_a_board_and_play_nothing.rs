use super::*;

#[test]
fn two_fingers_zoom_a_board_and_play_nothing() {
    let mut editor = editor(CHESS.to_vec()).with_size(PHONE);
    let before = editor.rect_of("game.tile.4.6");
    editor.pinch("game.tile.4.6", 2.0);
    editor.settle();
    let after = editor.rect_of("game.tile.4.6");
    assert!(after.width() > before.width() * 1.5, "{before:?} {after:?}");
    assert!(moves(&editor).is_empty());
    assert_eq!(
        editor.rect_of("game.tile.4.4").center().x,
        after.center().x,
        "the piece under the first finger isn't carried"
    );
}

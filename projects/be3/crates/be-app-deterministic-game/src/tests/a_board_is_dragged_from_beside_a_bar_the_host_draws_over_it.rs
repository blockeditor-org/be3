use super::*;
use be_sdk_beui::beui::{Sides, pos2};

/// What the bars over the table leave clear of its edge shows the table, and answers there. The
/// board stays clear of them, and its pieces are where they are pressed.
#[test]
fn a_board_is_dragged_from_beside_a_bar_the_host_draws_over_it() {
    let mut editor = editor(CHESS.to_vec())
        .with_size(Vec2::new(390.0, 844.0))
        .beneath(Sides::ZERO.left(80.0));
    editor.settle();
    let clear = editor.content_rect().expect("the game reports its board");
    assert_eq!(clear.left(), 80.0);
    let before = editor.rect_of("game.tile.0.0");
    assert!(before.left() >= 80.0, "{before:?} is clear of the bar");

    let from = editor.rect_of("game.tile.4.6").center();
    let to = editor.rect_of("game.tile.4.4").center();
    editor.drag(from, to);
    editor.settle();
    assert_eq!(editor.label("game.history.0.0"), "e4");

    assert_eq!(editor.pan_drags(), 0);
    let beside = pos2(30.0, clear.center().y);
    editor.drag_along(&[beside, beside + Vec2::new(40.0, 30.0)]);
    assert_eq!(editor.pan_drags(), 1, "the board goes with the pointer");
}

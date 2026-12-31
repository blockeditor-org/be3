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

    let beside = pos2(30.0, clear.center().y);
    let by = Vec2::new(40.0, 30.0);
    editor.drag_along(&[beside, beside + by]);
    let moved = editor.rect_of("game.tile.0.0").min - before.min;
    assert!(
        (moved - by).length() < 1.5,
        "the board goes with the pointer, by {moved:?}"
    );

    editor.zoom("game.tile.4.4", 2.0);
    editor.settle();
    let at = editor.rect_of("game.tile.4.4");
    assert!((at.width() / before.width() - 2.0).abs() < 0.1, "{at:?}");
    editor.drag(editor.rect_of("game.tile.4.6").center(), at.center());
    editor.settle();
    assert_eq!(editor.label("game.history.0.0"), "e4");
    let still = editor.rect_of("game.tile.4.4");
    assert_eq!(still, at, "a piece carried moves no board");
}

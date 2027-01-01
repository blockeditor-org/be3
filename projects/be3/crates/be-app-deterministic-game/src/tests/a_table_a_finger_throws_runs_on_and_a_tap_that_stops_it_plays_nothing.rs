use super::*;
use be_sdk_beui::beui::{TouchPhase, Vec2};
use std::time::Duration;

#[test]
fn a_table_a_finger_throws_runs_on_and_a_tap_that_stops_it_plays_nothing() {
    let mut editor = editor(CHESS.to_vec()).with_size(PHONE);
    // An empty square: a piece would be carried.
    let from = editor.rect_of("game.tile.4.4").center();
    let mut at = from;
    editor.fingers(TouchPhase::Start, &[(1, at)]);
    for _ in 0..6 {
        at += Vec2::new(12.0, 6.0);
        editor.advance(Duration::from_millis(16));
        editor.fingers(TouchPhase::Move, &[(1, at)]);
    }
    editor.fingers(TouchPhase::End, &[(1, at)]);
    let place = |editor: &BeuiTest<DeterministicGameRoot>| editor.rect_of("game.tile.4.6");
    let released = place(&editor);
    editor.advance(Duration::from_millis(100));
    editor.run();
    let running = place(&editor);
    assert!(running.left() > released.left() + 5.0, "it runs on");

    let pawn = running.center();
    editor.fingers(TouchPhase::Start, &[(1, pawn)]);
    let caught = place(&editor);
    editor.advance(Duration::from_millis(100));
    editor.run();
    editor.fingers(TouchPhase::End, &[(1, pawn)]);
    editor.settle();
    assert_eq!(place(&editor), caught, "the tap stops it");
    editor.tap("game.tile.4.4");
    editor.settle();
    assert!(moves(&editor).is_empty(), "and picked up no piece");
    editor.tap("game.tile.4.6");
    editor.tap("game.tile.4.4");
    editor.settle();
    assert_eq!(moves(&editor).len(), 1, "as the next one does");
}

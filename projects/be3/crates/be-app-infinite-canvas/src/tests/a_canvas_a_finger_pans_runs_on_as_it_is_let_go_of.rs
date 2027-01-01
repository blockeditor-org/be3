use super::*;
use be_sdk_beui::beui::{TouchPhase, Vec2};
use std::time::Duration;

#[test]
fn a_canvas_a_finger_pans_runs_on_as_it_is_let_go_of() {
    let shape = card();
    let mut editor = vector_phone(std::slice::from_ref(&shape));
    let shows = |editor: &BeuiTest<CanvasRoot>| {
        let id = format!("infinite-canvas.entity.{}", shape.id);
        editor.rect_of(&id).min
    };
    let mut at = editor.rect_of("infinite-canvas.canvas").min + Vec2::new(60.0, 120.0);
    let throw = |editor: &mut BeuiTest<CanvasRoot>, at: &mut Pos2| {
        editor.fingers(TouchPhase::Start, &[(1, *at)]);
        for _ in 0..6 {
            *at += Vec2::new(12.0, 6.0);
            editor.advance(Duration::from_millis(16));
            editor.fingers(TouchPhase::Move, &[(1, *at)]);
        }
        editor.fingers(TouchPhase::End, &[(1, *at)]);
    };
    throw(&mut editor, &mut at);
    let released = shows(&editor);
    editor.advance(Duration::from_millis(100));
    editor.run();
    let running = shows(&editor);
    assert!(
        running.x > released.x + 5.0 && running.y > released.y,
        "it runs on"
    );

    // A finger that lands on what runs stops it, and picks nothing it happened on.
    let under = editor.rect_of(&format!("infinite-canvas.entity.{}", shape.id));
    editor.fingers(TouchPhase::Start, &[(1, under.center())]);
    let caught = shows(&editor);
    editor.advance(Duration::from_millis(100));
    editor.run();
    assert_eq!(shows(&editor), caught, "caught");
    editor.fingers(TouchPhase::End, &[(1, under.center())]);
    editor.settle();
    assert_eq!(shows(&editor), caught);
    let selected = "infinite-canvas.selection-bar.delete";
    assert!(!editor.shown(selected));
    editor.tap(under.center());
    assert!(editor.shown(selected), "the next tap picks it");
}

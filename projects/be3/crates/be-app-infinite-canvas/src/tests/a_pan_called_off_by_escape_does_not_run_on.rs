use super::*;
use be_sdk_beui::beui::{Key, Modifiers, TouchPhase};
use std::time::Duration;

#[test]
fn a_pan_called_off_by_escape_does_not_run_on() {
    let shape = slab(1, CanvasPoint::default());
    let mut editor = vector_phone(std::slice::from_ref(&shape));
    let test_id = format!("infinite-canvas.entity.{}", shape.id);
    editor.tap(&test_id);
    let was = editor.rect_of(&test_id);
    let mut at = was.left_top() - Vec2::new(80.0, 60.0);
    editor.fingers(TouchPhase::Start, &[(1, at)]);
    for step in 0..6 {
        if step == 3 {
            assert!(editor.rect_of(&test_id).min.x > was.min.x, "it pans");
            editor.key(Key::Escape, Modifiers::NONE);
        }
        at += Vec2::new(12.0, 6.0);
        editor.advance(Duration::from_millis(16));
        editor.fingers(TouchPhase::Move, &[(1, at)]);
    }
    let stayed = editor.rect_of(&test_id);
    editor.fingers(TouchPhase::End, &[(1, at)]);
    editor.advance(Duration::from_millis(100));
    editor.settle();
    assert_eq!(editor.rect_of(&test_id), stayed);
}

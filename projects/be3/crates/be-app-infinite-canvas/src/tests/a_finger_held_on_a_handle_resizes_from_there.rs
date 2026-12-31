use super::*;
use be_sdk_beui::beui::TouchPhase;
use std::time::Duration;

#[test]
fn a_finger_held_on_a_handle_resizes_from_there() {
    let shape = card();
    let mut editor = phone(std::slice::from_ref(&shape));
    let test_id = format!("infinite-canvas.entity.{}", shape.id);
    editor.tap(&test_id);
    let from = editor.rect_of(&test_id).right_bottom() + Vec2::new(8.0, 8.0);
    editor.fingers(TouchPhase::Start, &[(1, from)]);
    editor.advance(Duration::from_secs(1));
    editor.run();
    for step in 1..=2 {
        let to = from + Vec2::new(20.0, 30.0) * step as f32;
        editor.fingers(TouchPhase::Move, &[(1, to)]);
        // Held again on the way.
        editor.advance(Duration::from_secs(1));
        editor.run();
    }
    editor.fingers(TouchPhase::End, &[(1, from + Vec2::new(40.0, 60.0))]);
    editor.settle();
    let resized = entities(&editor)[0].transform().size;
    let was = shape.transform().size;
    assert!(resized.x > was.x && resized.y > was.y, "{resized:?}");
    assert!(editor.shown("infinite-canvas.selection-bar"));
}

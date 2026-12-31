use super::*;
use be_sdk_beui::beui::TouchPhase;
use std::time::Duration;

#[test]
fn a_finger_lost_as_it_pans_leaves_the_canvas_there() {
    let shape = slab(1, CanvasPoint::default());
    let mut editor = vector_phone(std::slice::from_ref(&shape));
    let test_id = format!("infinite-canvas.entity.{}", shape.id);
    let was = editor.rect_of(&test_id);
    let mut at = was.left_top() - Vec2::new(60.0, 60.0);
    editor.fingers(TouchPhase::Start, &[(1, at)]);
    for _ in 0..6 {
        at += Vec2::new(12.0, 6.0);
        editor.advance(Duration::from_millis(16));
        editor.fingers(TouchPhase::Move, &[(1, at)]);
    }
    let panned = editor.rect_of(&test_id);
    assert!(panned.min.x > was.min.x + 20.0);
    editor.fingers(TouchPhase::Cancel, &[(1, at)]);
    editor.advance(Duration::from_millis(100));
    editor.settle();
    assert_eq!(
        editor.rect_of(&test_id),
        panned,
        "it neither runs on nor goes back"
    );

    let went = finger_drags(
        &mut editor,
        panned.center(),
        Vec2::new(40.0, 30.0),
        shape.id,
    );
    assert_eq!(
        went,
        Vec2::new(40.0, 30.0),
        "the next finger carries what it is on"
    );
}

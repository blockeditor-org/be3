use super::*;
use be_sdk_beui::beui::TouchPhase;

#[test]
fn a_finger_drops_a_shape_into_a_frame_but_not_a_locked_one() {
    for locked in [false, true] {
        let size = CanvasPoint::new(160.0, 160.0);
        let mut frame = frame(9, CanvasPoint::new(0.0, -100.0), size);
        frame.locked = locked;
        let mark = slab(1, CanvasPoint::new(0.0, 80.0));
        let mut editor = vector_phone(&[frame.clone(), mark.clone()]);
        let at = on_screen(&editor, &mark);

        editor.tap(at(0.0, 80.0));
        editor.advance(std::time::Duration::from_secs(1));
        editor.fingers(TouchPhase::Start, &[(1, at(0.0, 80.0))]);
        for y in [40.0, 0.0, -50.0, -100.0] {
            editor.fingers(TouchPhase::Move, &[(1, at(0.0, y))]);
        }
        editor.fingers(TouchPhase::End, &[(1, at(0.0, -100.0))]);
        editor.run();
        assert_eq!(
            holders(&editor, [mark.id]),
            [(!locked).then_some(frame.id)],
            "locked: {locked}"
        );
    }
}

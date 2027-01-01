use super::*;
use be_sdk_beui::beui::TouchPhase;

#[test]
fn a_finger_held_on_a_layer_carries_it_into_a_frame() {
    for locked in [false, true] {
        let mut frame = frame(
            9,
            CanvasPoint::new(-60.0, 0.0),
            CanvasPoint::new(100.0, 80.0),
        );
        frame.locked = locked;
        let mark = slab(1, CanvasPoint::new(160.0, 0.0));
        let mut editor = open_sized(
            &vector([mark.clone(), frame.clone()]),
            false,
            &[],
            Some(Vec2::new(900.0, 1400.0)),
        );
        let shows = |editor: &BeuiTest<CanvasRoot>| {
            editor.rect_of(&format!("infinite-canvas.entity.{}", mark.id))
        };
        let place = shows(&editor);
        let from = layer(&editor, mark.id).center();
        let into = layer(&editor, frame.id).center();
        editor.fingers(TouchPhase::Start, &[(1, from)]);
        editor.advance(std::time::Duration::from_secs(1));
        editor.run();
        editor.fingers(TouchPhase::Move, &[(1, from - Vec2::new(0.0, 12.0))]);
        editor.fingers(TouchPhase::Move, &[(1, into)]);
        editor.run();
        editor.fingers(TouchPhase::End, &[(1, into)]);
        editor.settle();
        let expected = (!locked).then_some(frame.id);
        assert_eq!(holders(&editor, [mark.id]), [expected], "locked: {locked}");
        assert_eq!(shows(&editor), place);
    }
}

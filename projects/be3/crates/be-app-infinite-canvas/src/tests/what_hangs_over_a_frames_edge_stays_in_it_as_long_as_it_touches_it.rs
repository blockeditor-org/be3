use super::*;

/// What is pressed beside the frame, that is: pressed on it, a thing goes where the pointer does.
#[test]
fn what_hangs_over_a_frames_edge_stays_in_it_as_long_as_it_touches_it() {
    let frame = frame(
        9,
        CanvasPoint::new(-60.0, 0.0),
        CanvasPoint::new(200.0, 200.0),
    );
    let mut held = slab(1, CanvasPoint::default());
    held.set_size(CanvasPoint::new(60.0, 60.0));
    held.center_at(CanvasPoint::new(40.0, 0.0));
    held.name_holder(frame.id);
    let canvas = [frame.clone(), held.clone()];
    let dropped = |from: f32, to: f32| {
        let mut editor = vector_editor(&canvas);
        let at = on_screen(&editor, &held);
        editor.drag(at(from, 0.0), at(to, 0.0));
        let [holder] = holders(&editor, [held.id]);
        holder
    };
    assert_eq!(dropped(60.0, 65.0), Some(frame.id), "a nudge beside it");
    assert_eq!(dropped(60.0, 80.0), Some(frame.id), "still over its edge");
    assert_eq!(dropped(60.0, 110.0), None, "clear of it");
    assert_eq!(dropped(20.0, 45.0), None, "pressed on it, let go beside it");
    assert_eq!(dropped(20.0, 30.0), Some(frame.id));

    let mut editor = vector_editor(&canvas);
    let at = on_screen(&editor, &held);
    editor.down(at(60.0, 0.0), PointerButton::Primary);
    editor.hover(at(70.0, 0.0));
    editor.hover(at(80.0, 0.0));
    editor.settle();
    editor.record();
    editor.hover(at(110.0, 0.0));
    editor.settle();
    editor.record();
    editor.snapshot("what_hangs_over_a_frames_edge_stays_in_it_as_long_as_it_touches_it");
}

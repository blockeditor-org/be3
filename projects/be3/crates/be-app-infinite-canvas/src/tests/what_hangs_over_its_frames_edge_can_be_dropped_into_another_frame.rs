use super::*;

#[test]
fn what_hangs_over_its_frames_edge_can_be_dropped_into_another_frame() {
    let outer = frame(
        9,
        CanvasPoint::new(-60.0, 0.0),
        CanvasPoint::new(200.0, 200.0),
    );
    let mut nested = frame(
        10,
        CanvasPoint::new(-60.0, 60.0),
        CanvasPoint::new(180.0, 60.0),
    );
    nested.name_holder(outer.id);
    let beside = frame(
        11,
        CanvasPoint::new(110.0, 0.0),
        CanvasPoint::new(60.0, 200.0),
    );
    let mut held = slab(1, CanvasPoint::default());
    held.set_size(CanvasPoint::new(60.0, 60.0));
    held.center_at(CanvasPoint::new(40.0, -40.0));
    held.name_holder(outer.id);
    let dropped = |to: [f32; 2]| {
        let mut editor =
            vector_editor(&[outer.clone(), held.clone(), nested.clone(), beside.clone()]);
        let at = on_screen(&editor, &held);
        editor.drag(at(60.0, -40.0), at(to[0], to[1]));
        let [holder] = holders(&editor, [held.id]);
        holder
    };
    assert_eq!(dropped([70.0, -30.0]), Some(outer.id), "a nudge beside it");
    assert_eq!(dropped([20.0, 60.0]), Some(nested.id));
    assert_eq!(dropped([85.0, -40.0]), Some(beside.id), "though it touches");
}

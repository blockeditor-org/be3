use super::*;

#[test]
fn a_placed_child_whose_move_changed_nothing_is_not_waited_for() {
    let child = EditorInstanceId(4);
    let layers = layers();
    let laid = Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 50.0)));
    let ask = |cameras: &mut Cameras, editor: EditorInstanceId, change: ViewChange| {
        let instance = if editor == child { 3 } else { 1 };
        cameras.keep(
            vec![spec(PanMode::TwoFinger)],
            vec![(instance, editor, change)],
            &[1, 3],
            |id| layers.iter().find(|layer| layer.id == id),
            move |_| laid,
        );
        shown(cameras)
    };
    // The camera zoomed out as far as it goes by its own editor: the child's zoom out, held at
    // that limit, changes nothing, and its next move goes through.
    let mut cameras = kept(PanMode::TwoFinger);
    let out = |factor| ViewChange::Zoom {
        factor,
        anchor: None,
    };
    assert!(ask(&mut cameras, EditorInstanceId(2), out(1.0 / 1024.0)).is_some());
    assert_eq!(
        ask(&mut cameras, child, out(0.5)),
        None,
        "held at its limit"
    );
    assert!(
        ask(&mut cameras, child, ViewChange::Pan(vec2(10.0, 0.0))).is_some(),
        "the move after one that changed nothing is not held back"
    );
    // So with a pan of nothing.
    let mut cameras = kept(PanMode::TwoFinger);
    assert_eq!(
        ask(&mut cameras, child, ViewChange::Pan(vec2(0.0, 0.0))),
        None
    );
    assert!(ask(&mut cameras, child, ViewChange::Pan(vec2(10.0, 0.0))).is_some());
}

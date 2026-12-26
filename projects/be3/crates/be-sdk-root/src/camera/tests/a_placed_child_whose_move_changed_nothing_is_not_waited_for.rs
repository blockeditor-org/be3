use super::*;

#[test]
fn a_placed_child_whose_move_changed_nothing_is_not_waited_for() {
    let child = EditorInstanceId(4);
    let layers = layers();
    let laid = Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 50.0)));
    let ask = |cameras: &mut Cameras, change: ViewChange| {
        cameras.keep(
            vec![spec(PanMode::TwoFinger)],
            vec![(3, child, change)],
            &[1, 3],
            |id| layers.iter().find(|layer| layer.id == id),
            move |_| laid,
            |_, _| None,
        );
        shown(cameras)
    };
    let mut cameras = kept(PanMode::TwoFinger);
    assert_eq!(ask(&mut cameras, ViewChange::Pan(vec2(0.0, 0.0))), None);
    assert!(ask(&mut cameras, ViewChange::Pan(vec2(10.0, 0.0))).is_some());
}

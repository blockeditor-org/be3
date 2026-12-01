use super::*;

#[test]
fn a_child_following_the_view_is_placed_in_the_frame_the_camera_moves() {
    let mut cameras = Cameras::default();
    keep(
        &mut cameras,
        vec![spec(PanMode::TwoFinger)],
        Vec::new(),
        &[1, 3],
    );
    let laid = looking((1, EditorInstanceId(2))).expect("a camera kept says where it looks");
    let place = Rect::from_min_size(pos2(300.0, 200.0), vec2(100.0, 50.0));
    route(
        &mut cameras,
        SCREEN,
        Input::PointerMoved(pos2(400.0, 300.0)),
    );
    route(
        &mut cameras,
        SCREEN,
        Input::Scroll(ScrollDelta::Pixels(vec2(0.0, -30.0))),
    );
    keep(
        &mut cameras,
        vec![spec(PanMode::TwoFinger)],
        Vec::new(),
        &[1, 3],
    );
    let now = looking((1, EditorInstanceId(2))).expect("and where it looks once moved");
    assert_eq!(
        through(place, laid, now).min,
        pos2(300.0, 170.0),
        "a child laid out against the view before is placed where the camera moved it, \
         before its placer lays it out again"
    );
}

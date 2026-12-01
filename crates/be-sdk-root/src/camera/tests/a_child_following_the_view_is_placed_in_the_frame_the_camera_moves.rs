use super::*;

#[test]
fn a_child_following_the_view_is_placed_in_the_frame_the_camera_moves() {
    let mut cameras = Cameras::default();
    let laid = Rect::from_min_max(pos2(100.0, 0.0), pos2(800.0, 600.0));
    let place = Rect::from_min_size(pos2(300.0, 200.0), vec2(100.0, 50.0));
    let spec = CameraSpec {
        followers: vec![Follower {
            instance: 3,
            editor: EditorInstanceId(4),
            rect: place,
            clip: Rect::from_min_max(pos2(0.0, 0.0), pos2(800.0, 600.0)),
            intrinsic: None,
        }],
        laid: Some((laid, 1.0)),
        ..spec(PanMode::TwoFinger)
    };
    keep(&mut cameras, vec![spec.clone()], Vec::new(), &[1, 3]);
    cameras.take_placed();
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
    let placed = cameras.take_placed();
    let child = placed
        .iter()
        .find(|placed| placed.instance == 3)
        .expect("the child is placed with the camera's move");
    assert_eq!(
        (child.content.min_x, child.content.min_y),
        (300.0, 170.0),
        "where the canvas will lay it out once it hears the camera moved"
    );
}

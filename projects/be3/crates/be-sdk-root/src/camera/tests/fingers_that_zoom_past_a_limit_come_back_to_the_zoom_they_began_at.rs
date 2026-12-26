use super::*;

#[test]
fn fingers_that_zoom_past_a_limit_come_back_to_the_zoom_they_began_at() {
    let mut cameras = kept(PanMode::TwoFinger);
    keep(
        &mut cameras,
        vec![spec(PanMode::TwoFinger)],
        vec![(1, EditorInstanceId(2), ViewChange::Zoom(20.0))],
        &[1],
    );
    let touch = |cameras: &mut Cameras, id, phase, x| {
        route(cameras, SCREEN, finger(id, phase, pos2(x, 300.0)));
        stand_still(cameras);
        cameras.cameras[0].shown().1
    };
    touch(&mut cameras, 0, TouchPhase::Start, 300.0);
    touch(&mut cameras, 1, TouchPhase::Start, 500.0);
    let zoom = touch(&mut cameras, 1, TouchPhase::Move, 700.0);
    assert!((zoom - MAX_ZOOM).abs() < 1e-3, "{zoom}");
    let zoom = touch(&mut cameras, 1, TouchPhase::Move, 500.0);
    assert!((zoom - 20.0).abs() < 1e-3, "{zoom}");
}

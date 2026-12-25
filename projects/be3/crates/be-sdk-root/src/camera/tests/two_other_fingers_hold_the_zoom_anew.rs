use super::*;

/// One of two lifts and lands elsewhere: the camera stays where it looks, and holds that zoom.
#[test]
fn two_other_fingers_hold_the_zoom_anew() {
    let mut cameras = kept(PanMode::TwoFinger);
    let touch = |cameras: &mut Cameras, id, phase, x| {
        route(cameras, SCREEN, finger(id, phase, pos2(x, 300.0)));
        stand_still(cameras);
        cameras.cameras[0].shown().1
    };
    touch(&mut cameras, 0, TouchPhase::Start, 300.0);
    touch(&mut cameras, 1, TouchPhase::Start, 500.0);
    let zoomed = touch(&mut cameras, 1, TouchPhase::Move, 700.0);
    assert!((zoomed - 2.0).abs() < 1e-3, "{zoomed}");
    touch(&mut cameras, 1, TouchPhase::End, 700.0);
    touch(&mut cameras, 2, TouchPhase::Start, 400.0);
    assert_eq!(touch(&mut cameras, 2, TouchPhase::Move, 405.0), zoomed);
    let zoom = touch(&mut cameras, 2, TouchPhase::Move, 500.0);
    assert!((zoom - 4.0).abs() < 1e-3, "twice as far apart: {zoom}");
}

use super::*;

#[test]
fn two_fingers_hold_the_zoom_they_began_at_while_they_pan() {
    let mut cameras = kept(PanMode::TwoFinger);
    let touch = |cameras: &mut Cameras, id, phase, x, y| {
        route(cameras, SCREEN, finger(id, phase, pos2(x, y)));
    };
    touch(&mut cameras, 0, TouchPhase::Start, 300.0, 300.0);
    touch(&mut cameras, 1, TouchPhase::Start, 500.0, 300.0);
    // They drift apart and together as they pan: only the pan moves it.
    touch(&mut cameras, 0, TouchPhase::Move, 320.0, 340.0);
    touch(&mut cameras, 1, TouchPhase::Move, 545.0, 340.0);
    let panned = shown(&mut cameras).expect("the pan moves it");
    let middle = (320.0 + 545.0) * 0.5 - 400.0;
    assert!(
        panned.min.distance(pos2(100.0 + middle, 40.0)) < 0.01,
        "{panned:?}"
    );
    assert_eq!(panned.width(), 700.0, "at the zoom it had");
    assert!(!cameras.moving(), "and asks for no frame");

    // Well apart, the zoom comes in over a few frames, about the fingers.
    touch(&mut cameras, 1, TouchPhase::Move, 720.0, 340.0);
    let about = pos2(520.0, 340.0);
    let (before, _) = cameras.cameras[0].shown();
    assert_eq!(before.width(), 700.0, "nothing jumps");
    let there = (about - before.min) / 1.0;
    let scales = stand_still(&mut cameras);
    assert!((4..12).contains(&scales.len()), "{scales:?}");
    assert!(
        scales.windows(2).all(|pair| pair[1] > pair[0]),
        "{scales:?}"
    );
    let (after, zoom) = cameras.cameras[0].shown();
    assert!((zoom - 2.0).abs() < 1e-3, "as far as the fingers: {zoom}");
    assert!((after.min + there * zoom).distance(about) < 0.1);

    // Back near where they began, it comes back to the zoom it had.
    touch(&mut cameras, 1, TouchPhase::Move, 525.0, 340.0);
    let scales = stand_still(&mut cameras);
    assert!(scales.len() >= 4, "{scales:?}");
    let (_, zoom) = cameras.cameras[0].shown();
    assert!((zoom - 1.0).abs() < 1e-3, "{zoom}");
}

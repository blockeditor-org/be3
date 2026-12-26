use super::*;

#[test]
fn fingers_hold_the_zoom_they_began_at_until_they_spread_past_it() {
    let mut pinch = PinchHold::new(200.0, (0.1, 10.0));
    for apart in [190.0, 215.0, 228.0, 175.0] {
        assert_eq!(pinch.moved(apart), 1.0, "{apart} apart holds");
        assert!(!pinch.moving());
    }

    // Past it, the zoom comes in over a few frames, each a small part of it.
    let mut zoom = pinch.moved(300.0);
    assert_eq!(zoom, 1.0, "nothing jumps");
    let mut frames = 0;
    while pinch.moving() {
        let step = pinch.step(FRAME);
        assert!((1.0..1.2).contains(&step), "a frame zooms by {step}");
        zoom *= step;
        frames += 1;
    }
    assert!((4..12).contains(&frames), "it caught up in {frames} frames");
    assert!((zoom - 1.5).abs() < 1e-3, "as far as the fingers: {zoom}");

    // From then on it is under the fingers, inside the hold's edge too.
    zoom *= pinch.moved(400.0);
    assert!((zoom - 2.0).abs() < 1e-3, "{zoom}");
    zoom *= pinch.moved(222.0);
    assert!((zoom - 1.11).abs() < 1e-3, "{zoom}");

    // Back near where they began, it comes back to the zoom it held.
    zoom *= pinch.moved(205.0);
    assert!(
        (zoom - 1.11).abs() < 1e-3,
        "nothing jumps back either: {zoom}"
    );
    zoom *= pinch.finish();
    assert!((zoom - 1.0).abs() < 1e-3, "{zoom}");
    assert_eq!(pinch.moved(190.0), 1.0, "and holds it again");
}

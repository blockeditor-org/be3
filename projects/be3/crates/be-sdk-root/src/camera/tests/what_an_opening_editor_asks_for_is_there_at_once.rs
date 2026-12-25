use super::*;

/// A map fits its region once it is laid out, frames after its camera first showed. Later, so is
/// what changes nothing; a command that does is glided to.
#[test]
fn what_an_opening_editor_asks_for_is_there_at_once() {
    let mut cameras = kept(PanMode::TwoFinger);
    let ask = |cameras: &mut Cameras, scale| {
        keep(
            cameras,
            vec![spec(PanMode::TwoFinger)],
            vec![(
                1,
                EditorInstanceId(2),
                ViewChange::Show(ViewTarget {
                    world: pos2(350.0, 300.0),
                    at: pos2(450.0, 300.0),
                    scale: Some(scale),
                }),
            )],
            &[1],
        );
        cameras.moving()
    };
    cameras.step(Duration::from_secs(1));
    cameras.step(Duration::from_secs(1) + MOTION_FRAME);
    assert!(!ask(&mut cameras, 3.0));
    assert!((cameras.cameras[0].shown().1 - 3.0).abs() < 1e-3);
    use_it(&mut cameras);
    assert!(!ask(&mut cameras, 3.0), "it is there");
    assert!(ask(&mut cameras, 1.0));
}

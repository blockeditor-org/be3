use super::*;

#[test]
fn a_view_a_child_asks_for_on_the_way_is_the_one_it_ends_at() {
    let mut cameras = kept(PanMode::TwoFinger);
    let layers = layers();
    let child = EditorInstanceId(4);
    use_it(&mut cameras);
    // The child's world is on the camera's, so it shows at half the camera's zoom.
    let ask = |cameras: &mut Cameras| {
        let told = ViewFrame {
            scale: cameras.cameras[0].shown().1 * 0.5,
            ..CHILD_VIEW
        };
        cameras.keep(
            vec![spec(PanMode::TwoFinger)],
            vec![(
                3,
                child,
                ViewChange::Show(ViewTarget {
                    world: Pos2::ZERO,
                    at: Pos2::ZERO,
                    scale: Some(1.0),
                }),
            )],
            &[1, 3],
            |id| layers.iter().find(|layer| layer.id == id),
            |_| None,
            |_, _| Some(told),
        );
    };
    ask(&mut cameras);
    cameras.step(Duration::from_secs(2));
    cameras.step(Duration::from_secs(2) + MOTION_FRAME * 3);
    let (_, on_the_way) = cameras.cameras[0].shown();
    assert!((1.1..1.99).contains(&on_the_way), "{on_the_way}");
    // Pressed again on the way.
    ask(&mut cameras);
    stand_still(&mut cameras);
    let (_, zoom) = cameras.cameras[0].shown();
    assert!((zoom - 2.0).abs() < 1e-3, "the child at 100%: {zoom}");
}

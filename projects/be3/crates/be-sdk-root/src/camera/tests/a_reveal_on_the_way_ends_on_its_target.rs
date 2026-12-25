use super::*;

#[test]
fn a_reveal_on_the_way_ends_on_its_target() {
    let mut cameras = kept(PanMode::TwoFinger);
    use_it(&mut cameras);
    let (world, at) = (pos2(500.0, 100.0), pos2(450.0, 300.0));
    let ask = |cameras: &mut Cameras, change| {
        keep(
            cameras,
            vec![spec(PanMode::TwoFinger)],
            vec![(1, EditorInstanceId(2), change)],
            &[1],
        );
    };
    ask(&mut cameras, ViewChange::Zoom(4.0));
    cameras.step(Duration::from_secs(1));
    cameras.step(Duration::from_secs(1) + MOTION_FRAME * 3);
    assert!(cameras.moving());
    ask(
        &mut cameras,
        ViewChange::Show(ViewTarget {
            world,
            at,
            scale: None,
        }),
    );
    stand_still(&mut cameras);
    let (rect, zoom) = cameras.cameras[0].shown();
    assert!((zoom - 4.0).abs() < 1e-3, "{zoom}");
    let shows = rect.min + world.to_vec2() * zoom;
    assert!(shows.distance(at) < 0.1, "{shows:?}");
}

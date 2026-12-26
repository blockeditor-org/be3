use super::*;

#[test]
fn a_view_past_the_limits_shows_what_it_is_about() {
    let mut cameras = kept(PanMode::TwoFinger);
    let world = pos2(500.0, 100.0);
    let at = pos2(450.0, 300.0);
    keep(
        &mut cameras,
        vec![spec(PanMode::TwoFinger)],
        vec![(
            1,
            EditorInstanceId(2),
            ViewChange::Show(ViewTarget {
                world,
                at,
                scale: Some(1000.0),
            }),
        )],
        &[1],
    );
    let (rect, zoom) = cameras.cameras[0].shown();
    assert_eq!(zoom, MAX_ZOOM);
    let shows = rect.min + world.to_vec2() * zoom;
    assert!(shows.distance(at) < 0.1, "{shows:?}");
}

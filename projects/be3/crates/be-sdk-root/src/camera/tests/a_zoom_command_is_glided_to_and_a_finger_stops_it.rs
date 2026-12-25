use super::*;

#[test]
fn a_zoom_command_is_glided_to_and_a_finger_stops_it() {
    let mut cameras = kept(PanMode::TwoFinger);
    let own = EditorInstanceId(2);
    let ask = |cameras: &mut Cameras, change| {
        keep(
            cameras,
            vec![spec(PanMode::TwoFinger)],
            vec![(1, own, change)],
            &[1],
        );
    };
    // Before a frame showed it, it is moved at once.
    ask(&mut cameras, ViewChange::Zoom(0.25));
    assert!(!cameras.moving());
    assert_eq!(cameras.cameras[0].shown().1, 0.25);
    cameras.step(Duration::from_secs(1));
    cameras.take_placed();

    // Then a step is on its way, and another goes on from where the first goes.
    ask(&mut cameras, ViewChange::Zoom(2.0));
    assert_eq!(cameras.cameras[0].shown().1, 0.25, "nothing jumps");
    cameras.step(Duration::from_secs(2));
    ask(&mut cameras, ViewChange::Zoom(2.0));
    let scales = stand_still(&mut cameras);
    assert!((8..20).contains(&scales.len()), "{scales:?}");
    assert!(
        scales.windows(2).all(|pair| pair[1] > pair[0]),
        "{scales:?}"
    );
    assert!((cameras.cameras[0].shown().1 - 1.0).abs() < 1e-4);

    // A finger that lands stops it where it is.
    ask(&mut cameras, ViewChange::Zoom(4.0));
    cameras.step(Duration::from_secs(4));
    let (_, on_the_way) = cameras.cameras[0].shown();
    assert!((1.0..4.0).contains(&on_the_way) && on_the_way > 1.0);
    route(
        &mut cameras,
        SCREEN,
        finger(0, TouchPhase::Start, pos2(300.0, 300.0)),
    );
    assert!(!cameras.moving());
    assert_eq!(cameras.cameras[0].shown().1, on_the_way);
}

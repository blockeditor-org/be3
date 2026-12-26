use super::*;

#[test]
fn a_change_asked_before_the_camera_shows_is_heard_once_it_does() {
    let mut cameras = Cameras::default();
    let world = FitArea::Rect(Rect::from_min_max(pos2(0.0, 0.0), pos2(1400.0, 1200.0)));
    keep(
        &mut cameras,
        Vec::new(),
        vec![(1, EditorInstanceId(2), ViewChange::KeepFitted(Some(world)))],
        &[1],
    );
    assert!(cameras.take_placed().is_empty());
    keep(
        &mut cameras,
        vec![spec(PanMode::TwoFinger)],
        Vec::new(),
        &[1],
    );
    let fitted = shown(&mut cameras).expect("the camera shows");
    assert!(
        (fitted.width() - 350.0).abs() < 0.5,
        "it fits the area kept fitted: {fitted:?}"
    );
    // What an instance that went asked goes with it.
    let mut cameras = Cameras::default();
    keep(
        &mut cameras,
        Vec::new(),
        vec![(1, EditorInstanceId(2), ViewChange::KeepFitted(Some(world)))],
        &[],
    );
    keep(
        &mut cameras,
        vec![spec(PanMode::TwoFinger)],
        Vec::new(),
        &[1],
    );
    assert_eq!(
        shown(&mut cameras).map(|rect| rect.width()),
        Some(700.0),
        "unfitted"
    );
}

use super::*;

#[test]
fn a_change_asked_before_the_camera_shows_is_heard_once_it_does() {
    let mut cameras = Cameras::default();
    keep(
        &mut cameras,
        Vec::new(),
        vec![(1, EditorInstanceId(2), ViewChange::Zoom(0.5))],
        &[1],
    );
    assert!(cameras.take_placed().is_empty());
    keep(
        &mut cameras,
        vec![spec(PanMode::TwoFinger)],
        Vec::new(),
        &[1],
    );
    assert_eq!(
        shown(&mut cameras).map(|rect| rect.width()),
        Some(350.0),
        "zoomed out"
    );
    // What an instance that went asked goes with it.
    let mut cameras = Cameras::default();
    keep(
        &mut cameras,
        Vec::new(),
        vec![(1, EditorInstanceId(2), ViewChange::Zoom(0.5))],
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
        "not zoomed"
    );
}

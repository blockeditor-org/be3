use super::*;

/// An editor that pans with one finger hands its press to the camera; a second finger pinches with
/// it from there.
#[test]
fn a_second_finger_turns_a_pan_with_one_into_a_pinch() {
    let mut cameras = kept(PanMode::OneFinger);
    let touch = |cameras: &mut Cameras, id, phase, x| {
        let input = finger(id, phase, pos2(x, 300.0));
        route(cameras, SCREEN, input).len()
    };
    touch(&mut cameras, 0, TouchPhase::Start, 300.0);
    let cancels = keep(
        &mut cameras,
        vec![spec(PanMode::OneFinger)],
        vec![(1, EditorInstanceId(2), ViewChange::PanDrag)],
        &[1],
    );
    assert_eq!(cancels.len(), 1);
    touch(&mut cameras, 0, TouchPhase::Move, 320.0);
    let panned = cameras.cameras[0].shown().0;

    assert_eq!(touch(&mut cameras, 1, TouchPhase::Start, 520.0), 0);
    touch(&mut cameras, 1, TouchPhase::Move, 720.0);
    stand_still(&mut cameras);
    let zoomed = cameras.cameras[0].shown().0;
    assert!(
        (zoomed.width() - panned.width() * 2.0).abs() < 0.01,
        "{panned:?} to {zoomed:?}"
    );

    // The one left moves nothing until it lifts.
    touch(&mut cameras, 1, TouchPhase::End, 720.0);
    assert_eq!(touch(&mut cameras, 0, TouchPhase::Move, 400.0), 0);
    assert_eq!(cameras.cameras[0].shown().0, zoomed);
}

use be_lib_ui_types::Motion;

use super::*;

#[test]
fn nothing_eases_for_a_person_who_wants_no_motion() {
    crate::set_preferences(be_sdk_api::Preferences {
        motion: Motion::Instant,
        ..Default::default()
    });
    let mut cameras = kept(PanMode::TwoFinger);
    cameras.step(Duration::from_secs(1));
    for (id, x) in [(0, 300.0), (1, 500.0)] {
        route(
            &mut cameras,
            SCREEN,
            finger(id, TouchPhase::Start, pos2(x, 300.0)),
        );
    }
    route(
        &mut cameras,
        SCREEN,
        finger(1, TouchPhase::Move, pos2(700.0, 300.0)),
    );
    assert!(!cameras.moving());
    assert!((cameras.cameras[0].shown().1 - 2.0).abs() < 1e-3);

    keep(
        &mut cameras,
        vec![spec(PanMode::TwoFinger)],
        vec![(1, EditorInstanceId(2), ViewChange::Zoom(0.5))],
        &[1],
    );
    assert!(!cameras.moving());
    assert!((cameras.cameras[0].shown().1 - 1.0).abs() < 1e-3);
}

use super::*;

#[test]
fn two_fingers_on_the_content_pinch_the_camera() {
    let mut cameras = kept(PanMode::TwoFinger);
    let finger = |finger| TouchId { device: 0, finger };
    let touch = |id, phase, at| Input::Touch {
        id,
        phase,
        pos: at,
        force: None,
    };
    // The first finger reaches the editor.
    let heard = route(
        &mut cameras,
        SCREEN,
        touch(finger(0), TouchPhase::Start, pos2(300.0, 300.0)),
    );
    assert_eq!(heard.len(), 1);
    // The second takes both: the editor hears the first cancelled, and nothing of the second.
    let heard = route(
        &mut cameras,
        SCREEN,
        touch(finger(1), TouchPhase::Start, pos2(500.0, 300.0)),
    );
    assert_eq!(heard.len(), 1);
    assert!(matches!(
        heard[0].input,
        Input::Touch {
            phase: TouchPhase::Cancel,
            ..
        }
    ));
    // Spreading them zooms about their middle.
    assert!(
        route(
            &mut cameras,
            SCREEN,
            touch(finger(1), TouchPhase::Move, pos2(700.0, 300.0)),
        )
        .is_empty()
    );
    let zoomed = shown(&mut cameras).expect("the pinch zooms");
    assert!((zoomed.width() - 700.0 * 2.0).abs() < 0.01, "{zoomed:?}");
    for id in [0, 1] {
        assert!(
            route(
                &mut cameras,
                SCREEN,
                touch(finger(id), TouchPhase::End, pos2(500.0, 300.0)),
            )
            .is_empty()
        );
    }
    // A lone finger reaches the editor again.
    assert_eq!(
        route(
            &mut cameras,
            SCREEN,
            touch(finger(2), TouchPhase::Start, pos2(300.0, 300.0)),
        )
        .len(),
        1
    );
}

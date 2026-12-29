use super::*;

/// The fingers `ids` land, are where `by` moved them from there and lift: what the editor hears.
fn tapped(cameras: &mut Cameras, ids: &[u64], by: Vec2) -> Vec<Input> {
    let at = |id: u64| pos2(300.0 + 60.0 * id as f32, 300.0);
    let mut heard = Vec::new();
    for id in ids {
        heard.extend(route(
            cameras,
            SCREEN,
            finger(*id, TouchPhase::Start, at(*id)),
        ));
    }
    for (phase, id) in [TouchPhase::Move, TouchPhase::End]
        .into_iter()
        .flat_map(|phase| ids.iter().map(move |id| (phase, *id)))
    {
        heard.extend(route(cameras, SCREEN, finger(id, phase, at(id) + by)));
    }
    let heard = heard.into_iter();
    heard.map(|delivery| delivery.input).collect()
}

/// The camera takes them as the second lands, so the app cannot tell by itself.
#[test]
fn several_fingers_that_tap_the_content_are_told_to_the_editor_and_move_nothing() {
    let mut cameras = kept(PanMode::TwoFinger);
    let before = cameras.cameras[0].viewport;
    for (ids, fingers) in [(&[0, 1][..], 2), (&[0, 1, 2][..], 3)] {
        let heard = tapped(&mut cameras, ids, vec2(3.0, 0.0));
        assert!(
            matches!(
                heard[..],
                [
                    Input::Touch {
                        phase: TouchPhase::Start,
                        ..
                    },
                    Input::Touch {
                        phase: TouchPhase::Cancel,
                        ..
                    },
                    Input::FingerTap(told),
                ] if told == fingers
            ),
            "{heard:?}"
        );
        assert_eq!(cameras.cameras[0].viewport, before, "a tap pans nothing");
    }

    let taps = |heard: &[Input]| {
        heard
            .iter()
            .any(|input| matches!(input, Input::FingerTap(_)))
    };
    assert!(!taps(&tapped(&mut cameras, &[0], Vec2::ZERO)), "one finger");
    assert!(
        !taps(&tapped(&mut cameras, &[0, 1], vec2(40.0, 0.0))),
        "a pan"
    );
    assert_ne!(cameras.cameras[0].viewport, before);

    // Held down longer than a tap.
    for (id, phase) in [(0, TouchPhase::Start), (1, TouchPhase::Start)] {
        route(&mut cameras, SCREEN, finger(id, phase, pos2(300.0, 300.0)));
    }
    crate::set_clock(Duration::from_secs(1), Duration::ZERO, 0);
    for id in [0, 1] {
        let lifted = finger(id, TouchPhase::End, pos2(300.0, 300.0));
        assert!(route(&mut cameras, SCREEN, lifted).is_empty(), "a hold");
    }
}

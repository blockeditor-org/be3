use be_lib_ui_types::CanvasTouch;

use super::*;

#[test]
fn with_canvas_touch_off_fingers_do_nothing_where_one_draws() {
    crate::set_preferences(be_sdk_api::Preferences {
        canvas_touch: CanvasTouch::Off,
        ..Default::default()
    });
    let mut cameras = kept(PanMode::TwoFinger);
    let before = cameras.cameras[0].viewport;
    let touch = |cameras: &mut Cameras, target, id, phase, at| {
        !route(cameras, target, finger(id, phase, at)).is_empty()
    };
    // Neither on its own surface nor on a card there, alone or as a pinch.
    for (id, target) in [(0, SCREEN), (1, CHILD)] {
        let at = pos2(350.0, 250.0);
        assert!(!touch(&mut cameras, target, id, TouchPhase::Start, at));
    }
    for id in [0, 1] {
        let at = pos2(400.0 + 100.0 * id as f32, 400.0);
        for phase in [TouchPhase::Move, TouchPhase::End] {
            assert!(!touch(&mut cameras, SCREEN, id, phase, at));
        }
    }
    assert_eq!(cameras.cameras[0].viewport, before, "it stays");

    // The tool bars over it still hear a finger, and the wheel still pans.
    let bar = pos2(750.0, 20.0);
    assert!(touch(&mut cameras, SCREEN, 2, TouchPhase::Start, bar));
    assert!(touch(&mut cameras, SCREEN, 2, TouchPhase::End, bar));
    route(
        &mut cameras,
        SCREEN,
        Input::PointerMoved(pos2(400.0, 300.0)),
    );
    let wheel = Input::Scroll(ScrollDelta::Pixels(vec2(0.0, 30.0)));
    assert!(route(&mut cameras, SCREEN, wheel).is_empty());
    assert_ne!(cameras.cameras[0].viewport, before);
}

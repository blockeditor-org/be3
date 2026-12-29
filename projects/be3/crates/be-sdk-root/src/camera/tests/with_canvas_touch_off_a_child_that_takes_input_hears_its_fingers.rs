use be_lib_ui_types::CanvasTouch;

use super::*;

/// Such as a checklist placed on a canvas, whether it holds the frame or not.
#[test]
fn with_canvas_touch_off_a_child_that_takes_input_hears_its_fingers() {
    crate::set_preferences(be_sdk_api::Preferences {
        canvas_touch: CanvasTouch::Off,
        ..Default::default()
    });
    let mut cameras = kept(PanMode::TwoFinger);
    // The right half of the child is a drawing of its own.
    let drawn = Rect::from_min_max(pos2(100.0, 0.0), pos2(200.0, 100.0));
    let spec = CameraSpec {
        taking: vec![taking(false, vec![drawn])],
        ..spec(PanMode::TwoFinger)
    };
    keep(&mut cameras, vec![spec], Vec::new(), &[1]);
    let mut hears = |target, at| {
        let heard = !route(&mut cameras, target, finger(0, TouchPhase::Start, at)).is_empty();
        route(&mut cameras, target, finger(0, TouchPhase::End, at));
        heard
    };
    assert!(hears(CHILD, pos2(350.0, 250.0)), "on its text");
    assert!(!hears(CHILD, pos2(450.0, 250.0)), "where it is drawn on");
    assert!(
        !hears(SCREEN, pos2(250.0, 450.0)),
        "on its placer's drawing"
    );
}

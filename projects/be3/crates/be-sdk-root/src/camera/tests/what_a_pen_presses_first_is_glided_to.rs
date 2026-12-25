use be_lib_ui_types::input::{Pen, PenPhase};

use super::*;

#[test]
fn what_a_pen_presses_first_is_glided_to() {
    let mut cameras = kept(PanMode::TwoFinger);
    let zoom_in = |cameras: &mut Cameras| {
        keep(
            cameras,
            vec![spec(PanMode::TwoFinger)],
            vec![(1, EditorInstanceId(2), ViewChange::Zoom(1.25))],
            &[1],
        );
        cameras.moving()
    };
    let pen = |phase| Input::Pen {
        phase,
        pos: pos2(400.0, 300.0),
        pen: Pen {
            pressure: 1.0,
            tilt: vec2(0.0, 0.0),
            eraser: false,
        },
    };
    route(&mut cameras, SCREEN, pen(PenPhase::Move));
    assert!(!zoom_in(&mut cameras), "nothing was pressed yet");
    route(
        &mut cameras,
        SCREEN,
        pen(PenPhase::Down(PointerButton::Primary)),
    );
    assert!(zoom_in(&mut cameras));
}

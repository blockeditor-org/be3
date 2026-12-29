use be_lib_ui_types::input::Pen;

use super::*;

/// The palm of the hand that writes lands with the pen, before it or after.
#[test]
fn fingers_beside_a_pen_or_that_carry_something_do_not_tap() {
    let mut cameras = kept(PanMode::TwoFinger);
    let pen = |cameras: &mut Cameras, phase| {
        let pen = Input::Pen {
            phase,
            pos: pos2(500.0, 500.0),
            pen: Pen::default(),
        };
        route(cameras, SCREEN, pen);
    };
    let down = PenPhase::Down(PointerButton::Primary);
    let up = PenPhase::Up(PointerButton::Primary);

    let told = tap(&mut cameras, SCREEN, |cameras| pen(cameras, down));
    assert!(told.is_empty(), "the pen landed among them");
    let told = tap(&mut cameras, SCREEN, |_| {});
    assert!(told.is_empty(), "it was down as they landed");
    pen(&mut cameras, up);
    assert_eq!(tap(&mut cameras, SCREEN, |_| {}), [SCREEN]);

    let told = tap(&mut cameras, SCREEN, |cameras| {
        cameras.forget_finger(TouchId {
            device: 0,
            finger: 1,
        });
    });
    assert!(told.is_empty(), "one carries something");
}

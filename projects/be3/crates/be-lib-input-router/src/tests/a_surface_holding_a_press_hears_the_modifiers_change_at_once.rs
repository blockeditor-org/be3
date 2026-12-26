use super::*;

/// A window holding a press it took under Super+drag, without the keyboard, hears the modifiers
/// change as the drag goes on, before the pointer next moves or lifts: Super let go mid-drag, and
/// Shift pressed; a surface holding nothing hears nothing of it.
#[test]
fn a_surface_holding_a_press_hears_the_modifiers_change_at_once() {
    let mut test = canvas_with_editor();
    test.surfaces[1].claims = Some((Modifiers::LOGO, rect(100.0, 100.0, 600.0, 600.0)));
    test.surfaces[1].focus = false;
    let mut router = Router::new(ROOT);
    router.route(&test, press(50.0, 50.0, true));
    router.route(&test, press(50.0, 50.0, false));
    let focused = router.focused();

    router.route(&test, Input::Modifiers(Modifiers::LOGO));
    router.route(&test, press(250.0, 250.0, true));
    assert_eq!(router.pressed(), Some(CANVAS), "the window holds the press");
    assert_ne!(focused, Some(CANVAS), "without the keyboard");

    let let_go = router.route(&test, Input::Modifiers(Modifiers::NONE));
    assert_eq!(
        inputs_for(&let_go, CANVAS),
        [Input::Modifiers(Modifiers::NONE)],
        "it hears Super let go at once"
    );
    let shifted = router.route(&test, Input::Modifiers(Modifiers::SHIFT));
    assert_eq!(
        inputs_for(&shifted, CANVAS),
        [Input::Modifiers(Modifiers::SHIFT)]
    );
    let released = router.route(&test, press(250.0, 250.0, false));
    assert!(
        !inputs_for(&released, CANVAS).contains(&Input::Modifiers(Modifiers::SHIFT)),
        "its release is not told them again"
    );

    let after = router.route(&test, Input::Modifiers(Modifiers::NONE));
    assert!(
        inputs_for(&after, CANVAS).is_empty(),
        "holding nothing, it hears nothing until its next press"
    );
}

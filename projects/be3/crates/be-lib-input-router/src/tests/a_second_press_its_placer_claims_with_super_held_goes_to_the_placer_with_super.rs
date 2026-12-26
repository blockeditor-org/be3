use super::*;

/// The desktop's Super+drag twice: the window that took the first press lost the keyboard back
/// to the editor with Super still held, and forgot it then, so it hears Super again as the
/// second press makes it take the keyboard.
#[test]
fn a_second_press_its_placer_claims_with_super_held_goes_to_the_placer_with_super() {
    let mut test = canvas_with_editor();
    test.surfaces[1].claims = Some((Modifiers::LOGO, rect(100.0, 100.0, 600.0, 600.0)));
    let mut router = Router::new(ROOT);
    router.focus(Some(EDITOR));
    for time in ["first", "second"] {
        router.route(&test, Input::Modifiers(Modifiers::LOGO));
        let pressed = router.route(&test, press(250.0, 250.0, true));
        assert_eq!(
            router.pressed(),
            Some(CANVAS),
            "the window takes the {time} press"
        );
        assert_eq!(
            inputs_for(&pressed, CANVAS)[..2],
            [Input::Focus(true), Input::Modifiers(Modifiers::LOGO)],
            "and hears Super is held as it takes the keyboard, the {time} time"
        );
        router.route(&test, press(250.0, 250.0, false));
        router.focus(Some(EDITOR));
        router.route(&test, Input::Modifiers(Modifiers::NONE));
    }
}

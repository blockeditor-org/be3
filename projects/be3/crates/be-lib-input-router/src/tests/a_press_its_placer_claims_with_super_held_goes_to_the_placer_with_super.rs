use super::*;

/// The desktop's Super+drag over a window's content: the window claims presses with Super held
/// over the editor it places, so the press goes to the window, which hears Super is held as it
/// takes the keyboard, though Super was pressed while the keyboard was elsewhere.
#[test]
fn a_press_its_placer_claims_with_super_held_goes_to_the_placer_with_super() {
    let mut test = canvas_with_editor();
    test.surfaces[1].claims = Some((Modifiers::LOGO, rect(100.0, 100.0, 600.0, 600.0)));
    let mut router = Router::new(ROOT);

    // Without Super, the editor takes the press.
    router.route(&test, press(250.0, 250.0, true));
    assert_eq!(router.pressed(), Some(EDITOR));
    router.route(&test, press(250.0, 250.0, false));

    router.route(&test, Input::Modifiers(Modifiers::LOGO));
    let pressed = router.route(&test, press(250.0, 250.0, true));
    assert_eq!(router.pressed(), Some(CANVAS), "the window takes the press");
    let heard = inputs_for(&pressed, CANVAS);
    assert_eq!(
        heard[..2],
        [Input::Focus(true), Input::Modifiers(Modifiers::LOGO)],
        "and hears Super is held as it takes the keyboard"
    );
    assert!(
        inputs_for(&pressed, EDITOR)
            .iter()
            .all(|input| !matches!(input, Input::PointerButton { .. }))
    );
    router.route(&test, press(250.0, 250.0, false));

    // Outside its claim, the editor keeps the press.
    test.surfaces[1].claims = Some((Modifiers::LOGO, rect(500.0, 500.0, 100.0, 100.0)));
    router.route(&test, press(250.0, 250.0, true));
    assert_eq!(router.pressed(), Some(EDITOR));
}

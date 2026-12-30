use super::*;

/// What a press would reach (drive's `hit`) weighs what routing it would: the surface under it,
/// a placer claiming it with the modifiers held, and the surface a held press keeps the mouse
/// for; reading it routes nothing.
#[test]
fn what_a_press_reaches_is_read_without_routing_it() {
    let mut test = canvas_with_editor();
    test.surfaces[1].claims = Some((Modifiers::LOGO, rect(100.0, 100.0, 600.0, 600.0)));
    let mut router = Router::new(ROOT);
    let at = pos2(250.0, 250.0);
    assert_eq!(
        router.reaches(&test, Pointer::Mouse, PointerButton::Primary, at),
        Some(EDITOR),
        "the surface under it"
    );
    router.route(&test, Input::Modifiers(Modifiers::LOGO));
    assert_eq!(
        router.reaches(&test, Pointer::Mouse, PointerButton::Primary, at),
        Some(CANVAS),
        "the placer claiming it with Super held"
    );
    router.route(&test, Input::Modifiers(Modifiers::NONE));
    router.route(&test, press(50.0, 50.0, true));
    let held = router.pressed();
    assert_eq!(
        router.reaches(&test, Pointer::Mouse, PointerButton::Primary, at),
        held,
        "the surface the mouse's held press is for, wherever it lands"
    );
    assert_eq!(router.pressed(), held, "reading it routes nothing");
    router.route(&test, press(50.0, 50.0, false));
    assert_eq!(
        router.reaches(&test, Pointer::Mouse, PointerButton::Primary, at),
        Some(EDITOR)
    );
}

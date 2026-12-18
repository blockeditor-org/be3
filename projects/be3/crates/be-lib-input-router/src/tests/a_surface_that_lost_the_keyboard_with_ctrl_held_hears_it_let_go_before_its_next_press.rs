use super::*;

/// What a surface heard held stays through losing the keyboard: one that lost it with Ctrl held
/// hears Ctrl let go (`Modifiers(NONE)`) before its next press, once Ctrl was released while
/// another surface had the keyboard, so Ctrl never sticks in it.
#[test]
fn a_surface_that_lost_the_keyboard_with_ctrl_held_hears_it_let_go_before_its_next_press() {
    let test = canvas_with_editor();
    let mut router = Router::new(ROOT);
    router.focus(Some(EDITOR));
    router.route(&test, Input::Modifiers(Modifiers::CTRL));
    router.focus(Some(CANVAS));
    router.route(&test, Input::Modifiers(Modifiers::NONE));
    let pressed = router.route(&test, press(250.0, 250.0, true));
    let heard = inputs_for(&pressed, EDITOR);
    let first_press = heard
        .iter()
        .position(|input| matches!(input, Input::PointerButton { .. }))
        .expect("the editor hears the press");
    assert!(
        heard[..first_press].contains(&Input::Modifiers(Modifiers::NONE)),
        "it hears Ctrl let go before the press: {heard:?}"
    );
}

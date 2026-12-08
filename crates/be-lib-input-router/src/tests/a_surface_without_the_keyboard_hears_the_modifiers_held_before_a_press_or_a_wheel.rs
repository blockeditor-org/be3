use be_lib_geometry::vec2;
use be_lib_ui_types::input::ScrollDelta;

use super::*;

/// A surface that never takes the keyboard (a popup, the on-screen keyboard, a window claiming
/// Super+drag that takes no focus) and one scrolled without the keyboard hear the modifiers held
/// before what reaches them, as be-host's `Replay` tells a view, and only when they changed.
#[test]
fn a_surface_without_the_keyboard_hears_the_modifiers_held_before_a_press_or_a_wheel() {
    let mut test = canvas_with_editor();
    test.surfaces[1].claims = Some((Modifiers::LOGO, rect(100.0, 100.0, 600.0, 600.0)));
    test.surfaces[1].focus = false;
    let mut router = Router::new(ROOT);
    router.route(&test, press(50.0, 50.0, true));
    router.route(&test, press(50.0, 50.0, false));

    router.route(&test, Input::Modifiers(Modifiers::LOGO));
    let pressed = router.route(&test, press(250.0, 250.0, true));
    assert_eq!(router.pressed(), Some(CANVAS), "the window takes the press");
    assert_eq!(
        inputs_for(&pressed, CANVAS)[0],
        Input::Modifiers(Modifiers::LOGO),
        "and hears Super held first, though the keyboard stays where it was"
    );
    let released = router.route(&test, press(250.0, 250.0, false));
    assert!(
        !inputs_for(&released, CANVAS).contains(&Input::Modifiers(Modifiers::LOGO)),
        "its release is not told again"
    );

    // Ctrl+wheel over the editor, which never had the keyboard.
    router.route(&test, Input::Modifiers(Modifiers::CTRL));
    let scrolled = router.route(&test, Input::Scroll(ScrollDelta::Pixels(vec2(0.0, 4.0))));
    assert_eq!(
        inputs_for(&scrolled, EDITOR),
        vec![
            Input::Modifiers(Modifiers::CTRL),
            Input::Scroll(ScrollDelta::Pixels(vec2(0.0, 4.0))),
        ],
        "the wheel reaches it with Ctrl held"
    );
}

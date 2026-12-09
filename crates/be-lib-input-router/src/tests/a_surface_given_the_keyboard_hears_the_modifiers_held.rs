use super::*;

/// A surface the host gives the keyboard (`focus`) with Shift held hears Shift as it gets it, as
/// be-host's `Replay` tells a view gaining the keyboard.
#[test]
fn a_surface_given_the_keyboard_hears_the_modifiers_held() {
    let test = canvas_with_editor();
    let mut router = Router::new(ROOT);
    router.route(&test, Input::Modifiers(Modifiers::SHIFT));
    let focused = router.focus(Some(EDITOR));
    assert_eq!(
        inputs_for(&focused, EDITOR),
        vec![Input::Focus(true), Input::Modifiers(Modifiers::SHIFT)]
    );
}

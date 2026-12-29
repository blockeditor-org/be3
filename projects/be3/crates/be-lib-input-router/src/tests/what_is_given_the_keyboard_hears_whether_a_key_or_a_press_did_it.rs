use super::*;

/// As the editor heard only its own keys and presses, those the canvas had say whether the focus
/// shows there.
#[test]
fn what_is_given_the_keyboard_hears_whether_a_key_or_a_press_did_it() {
    let test = canvas_with_editor();
    let mut router = Router::new(ROOT);
    let told = |router: &mut Router<u32>| {
        router.focus(Some(CANVAS));
        let mut told = inputs_for(&router.focus(Some(EDITOR)), EDITOR);
        told.retain(|input| matches!(input, Input::FocusVisible(_)));
        told
    };
    assert_eq!(told(&mut router), [], "nothing was pressed yet");

    router.focus(Some(EDITOR));
    router.route(&test, key(Key::Escape, true));
    router.route(&test, key(Key::Escape, false));
    router.route(&test, press(850.0, 850.0, true));
    router.route(&test, press(850.0, 850.0, false));
    assert_eq!(
        told(&mut router),
        [Input::FocusVisible(false)],
        "a press elsewhere came after the key the editor heard"
    );

    router.intercept(vec![KeyChord::new(Key::Tab, Modifiers::CTRL)]);
    router.route(&test, Input::Modifiers(Modifiers::CTRL));
    assert_eq!(
        told(&mut router),
        [Input::FocusVisible(false)],
        "a modifier alone may go with a press"
    );
    router.route(&test, key(Key::Tab, true));
    assert_eq!(
        told(&mut router),
        [Input::FocusVisible(true)],
        "a chord that the compositor took moved it there"
    );
}

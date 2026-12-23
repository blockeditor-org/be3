use super::*;

#[test]
fn the_window_keys_answer_nothing_while_the_screen_is_locked() {
    let mut fixture = Fixture::with_windows(&[1, 2]);
    let taken = KeyChord::new(Key::F4, Modifiers::ALT);
    assert!(fixture.intercepted().contains(&taken));
    fixture.around.update(|around| around.locked = true);
    fixture.test.settle();
    for (modifiers, key) in [
        (Modifiers::ALT, Key::F4),
        (Modifiers::LOGO, Key::ArrowLeft),
        (Modifiers::LOGO, Key::ArrowUp),
        (Modifiers::LOGO, Key::ArrowDown),
        (Modifiers::LOGO, Key::D),
    ] {
        assert!(
            !fixture.press(modifiers, key),
            "{modifiers:?}+{key:?} is not taken while the screen is locked"
        );
        fixture.test.key(key, modifiers);
        fixture.test.settle();
    }
    assert!(
        fixture.closed.get_untracked().is_empty()
            && fixture.window_rect(1).is_some()
            && fixture.window_rect(2).is_some(),
        "nor does anything to a window"
    );
}

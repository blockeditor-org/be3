use super::*;

#[test]
fn the_window_keys_use_ctrl_alt_where_the_system_keeps_super() {
    let mut fixture = Fixture::with_windows(&[1, 2]);
    fixture.around.update(|around| around.keeps_super = true);
    fixture.test.settle();
    let intercepted = fixture.intercepted();
    for (modifiers, key) in [
        (Modifiers::LOGO, Key::ArrowLeft),
        (Modifiers::LOGO, Key::D),
        (Modifiers::LOGO, Key::F),
        (Modifiers::ALT, Key::F4),
        (Modifiers::LOGO, Key::Tab),
        (shifted(Modifiers::LOGO), Key::Tab),
    ] {
        assert!(
            !intercepted.contains(&KeyChord::new(key, modifiers)),
            "{modifiers:?}+{key:?} is left to the system"
        );
    }
    let ctrl_alt = Modifiers {
        alt: true,
        ..Modifiers::CTRL
    };
    assert!(fixture.press(ctrl_alt, Key::ArrowLeft));
    let snapped = fixture.window_rect(2).expect("window 2 shows");
    assert!(
        snapped.width() > WINDOW.x && snapped.left() < 16.0,
        "Ctrl+Alt+Left snaps the window: {snapped:?}"
    );
    assert!(fixture.press(Modifiers::CTRL, Key::F4));
    assert_eq!(fixture.closed.get_untracked(), [2], "and Ctrl+F4 closes it");

    let mut fixture = Fixture::with_windows(&[1, 2]);
    fixture.around.update(|around| around.keeps_super = true);
    fixture.join_first_two();
    assert!(fixture.press(ctrl_alt, Key::PageDown));
    assert!(
        fixture.window_rect(1).is_some() && fixture.window_rect(2).is_none(),
        "Ctrl+Alt+PageDown shows the window's next tab"
    );
    assert!(fixture.press(ctrl_alt, Key::PageUp));
    assert!(
        fixture.window_rect(2).is_some(),
        "and Ctrl+Alt+PageUp walks back"
    );
}

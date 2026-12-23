use super::*;

#[test]
fn the_window_keys_close_hide_and_cycle_windows() {
    let mut fixture = Fixture::with_windows(&[1, 2, 3]);
    assert!(fixture.press(Modifiers::ALT, Key::F4));
    assert_eq!(
        fixture.closed.get_untracked(),
        [3],
        "Alt+F4 asks the window with the keyboard to close"
    );

    fixture.asking.set(Some(3));
    fixture.test.settle();
    assert!(fixture.press(Modifiers::ALT, Key::F4));
    assert_eq!(
        fixture.closed.get_untracked(),
        [3, DIALOG],
        "over its dialog it asks the dialog instead"
    );
    fixture.asking.set(None);
    fixture.test.settle();

    assert!(fixture.press(Modifiers::LOGO, Key::Backtick));
    assert_eq!(
        fixture.layout.focused(),
        Some(1),
        "Super+` moves to the program's next window, past the other program's"
    );
    fixture.layout.show(&2);
    fixture.test.settle();
    assert!(
        !fixture.press(Modifiers::LOGO, Key::Backtick),
        "a program with one window leaves it alone"
    );

    assert!(fixture.press(Modifiers::LOGO, Key::D));
    assert!(
        [1, 2, 3]
            .iter()
            .all(|window| fixture.window_rect(*window).is_none()),
        "Super+D hides every window"
    );
    assert!(fixture.press(Modifiers::LOGO, Key::D));
    assert!(
        [1, 2, 3]
            .iter()
            .all(|window| fixture.window_rect(*window).is_some()),
        "a second Super+D shows them all again"
    );

    assert!(fixture.press(Modifiers::LOGO, Key::F));
    assert_eq!(
        fixture.layout.fullscreen(),
        Some(2),
        "Super+F shows the window with the keyboard full screen"
    );
    assert!(fixture.press(Modifiers::LOGO, Key::F));
    assert_eq!(fixture.layout.fullscreen(), None, "and out of it again");
}

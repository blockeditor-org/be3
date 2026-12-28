use super::*;

const SUPER: Modifiers = Modifiers {
    logo: true,
    ..Modifiers::NONE
};

fn key(key: Key, pressed: bool) -> Input {
    Input::Key(Keystroke {
        key: Some(key),
        pressed,
        repeat: false,
        evdev: None,
        text: None,
    })
}

#[test]
fn a_modifier_pressed_and_let_go_alone_is_a_tap() {
    let mut keys = Intercepting {
        editors: vec![Taking {
            taps: vec![Key::Logo],
            ..taking(&[])
        }],
        ..Intercepting::default()
    };
    let (down, up) = (key(Key::Logo, true), key(Key::Logo, false));
    assert_eq!(keys.tap(None, &down, SUPER), None);
    assert_eq!(keys.tap(None, &up, Modifiers::NONE), Some((0, Key::Logo)));

    keys.tap(None, &down, SUPER);
    keys.tap(None, &key(Key::A, true), SUPER);
    keys.tap(None, &key(Key::A, false), SUPER);
    assert_eq!(
        keys.tap(None, &up, Modifiers::NONE),
        None,
        "Super held over another key is a chord"
    );

    let mut keys = Intercepting::default();
    keys.tap(None, &down, SUPER);
    assert_eq!(
        keys.tap(None, &up, Modifiers::NONE),
        None,
        "nor is a tap of a key the session does not intercept"
    );
}

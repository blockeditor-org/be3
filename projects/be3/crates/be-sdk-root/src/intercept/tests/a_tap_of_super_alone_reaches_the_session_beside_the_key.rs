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
fn a_tap_of_super_alone_reaches_the_session_beside_the_key() {
    // The desktop intercepts Super's tap: pressed and let go alone, the session hears the tap,
    // and the focus hears the key's own press and release as before.
    let mut keys = Intercepting {
        taps: vec![Key::Logo],
        ..Intercepting::default()
    };
    let screen = Some(Handed::Screen(SESSION, SESSION_SURFACE));
    let focus = |input| to(PALETTE, PALETTE_SURFACE, input, SUPER);
    let pressed = keys.hand(
        None,
        ROOT,
        HandsTo {
            screen: screen,
            ..HandsTo::default()
        },
        vec![focus(key(Key::Logo, true))],
        None,
    );
    assert_eq!(pressed, [focus(key(Key::Logo, true))]);
    let released = keys.hand(
        None,
        ROOT,
        HandsTo {
            screen: screen,
            ..HandsTo::default()
        },
        vec![focus(key(Key::Logo, false))],
        None,
    );
    let inputs: Vec<(LayerId, &Input)> = released
        .iter()
        .map(|delivery| (delivery.target, &delivery.input))
        .collect();
    assert_eq!(
        inputs,
        [
            (SESSION, &Input::InterceptedTap(Key::Logo)),
            (PALETTE, &key(Key::Logo, false)),
        ],
        "the session hears the tap, and the focus the release"
    );

    // Super held over another key is a chord, not a tap.
    keys.hand(
        None,
        ROOT,
        HandsTo {
            screen: screen,
            ..HandsTo::default()
        },
        vec![focus(key(Key::Logo, true))],
        None,
    );
    keys.hand(
        None,
        ROOT,
        HandsTo {
            screen: screen,
            ..HandsTo::default()
        },
        vec![focus(key(Key::A, true))],
        None,
    );
    let released = keys.hand(
        None,
        ROOT,
        HandsTo {
            screen: screen,
            ..HandsTo::default()
        },
        vec![focus(key(Key::Logo, false))],
        None,
    );
    assert!(
        released
            .iter()
            .all(|delivery| delivery.input != Input::InterceptedTap(Key::Logo)),
        "a key pressed under Super makes it no tap: {released:?}"
    );

    // Nor is a tap of a key the session does not intercept.
    let mut keys = Intercepting::default();
    keys.hand(
        None,
        ROOT,
        HandsTo {
            screen: screen,
            ..HandsTo::default()
        },
        vec![focus(key(Key::Logo, true))],
        None,
    );
    let released = keys.hand(
        None,
        ROOT,
        HandsTo {
            screen: screen,
            ..HandsTo::default()
        },
        vec![focus(key(Key::Logo, false))],
        None,
    );
    assert_eq!(released, [focus(key(Key::Logo, false))]);
}

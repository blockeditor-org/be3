use super::*;

const PROGRAM: LayerId = LayerId(9);
const PROGRAM_SURFACE: Surface = Surface::Host(4);

/// The input each layer hears of `key` pressed with `held`, which the router handed the root's
/// layer.
fn pressed(
    keys: &mut Intercepting,
    hearer: Hearer,
    key: Key,
    held: Modifiers,
) -> Vec<(LayerId, Input)> {
    let press = Input::Key(Keystroke {
        key: Some(key),
        pressed: true,
        repeat: false,
        evdev: None,
        text: None,
    });
    let screen = Some(Handed::Screen(SESSION, SESSION_SURFACE));
    let routed = vec![to(ROOT, Surface::Root(0), press, held)];
    let heard = keys.hand(None, ROOT, session(screen), hearer, routed, None);
    let heard = heard.into_iter();
    heard
        .map(|delivery| (delivery.target, delivery.input))
        .filter(|(_, input)| !matches!(input, Input::Modifiers(_)))
        .collect()
}

#[test]
fn a_view_that_wants_every_key_loses_them_to_super_escape_alone() {
    let mut keys = intercepting();
    keys.own = vec![
        KeyChord::new(Key::F6, Modifiers::NONE),
        KeyChord::new(Key::L, Modifiers::LOGO),
    ];
    let every_key = Hearer {
        at: Some((PROGRAM, PROGRAM_SURFACE)),
        every_key: true,
        holds_pointer: false,
    };
    let taken = |key| Input::InterceptedKey {
        key,
        pressed: true,
        repeat: false,
    };
    for (key, held) in [(Key::F6, Modifiers::NONE), (Key::Tab, CTRL)] {
        let heard = pressed(&mut keys, every_key, key, held);
        assert!(
            matches!(&heard[..], [(PROGRAM, Input::Key(_))]),
            "the root's chords and the session's reach it as keys: {heard:?}"
        );
    }
    let heard = pressed(&mut keys, every_key, Key::L, Modifiers::LOGO);
    assert_eq!(heard[0], (PROGRAM, taken(Key::L)));
    assert_eq!(heard[1].0, ROOT, "Super+L still locks the session");
    assert_eq!(keys.taken_back, None);
    let heard = pressed(&mut keys, every_key, Key::Escape, Modifiers::LOGO);
    assert_eq!(heard[0], (PROGRAM, taken(Key::Escape)));
    assert_eq!(keys.taken_back, Some((None, PROGRAM)));

    // Its keys taken back, the session has its chords again, and tells the program it took one.
    let hearer = Hearer {
        every_key: false,
        ..every_key
    };
    let heard = pressed(&mut keys, hearer, Key::Tab, CTRL);
    assert_eq!(
        heard,
        [(PROGRAM, taken(Key::Tab)), (SESSION, taken(Key::Tab))]
    );
    let heard = pressed(&mut keys, hearer, Key::Escape, Modifiers::LOGO);
    assert!(
        matches!(&heard[..], [(PROGRAM, Input::Key(_))]),
        "with nothing to take back, Super+Escape is the program's: {heard:?}"
    );
}

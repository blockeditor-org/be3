use super::*;

const DOCK: LayerId = LayerId(4);
const DOCK_SURFACE: Surface = Surface::Root(2);

/// The dock takes Ctrl+W and Ctrl+Tab. While a shell has the keyboard, Ctrl+W is its own.
#[test]
fn a_shell_keeps_ctrl_and_a_letter_from_the_roots_dock() {
    let mut keys = Intercepting {
        by: Some(Interceptor {
            layer: DOCK,
            surface: DOCK_SURFACE,
            chords: vec![KeyChord::new(Key::W, CTRL), KeyChord::new(Key::Tab, CTRL)],
            handles_back: false,
            carries: false,
            holds_back: false,
        }),
        ..Intercepting::default()
    };
    let hands = HandsTo {
        editors: Vec::new(),
        by: Some(Handed::Screen(DOCK, DOCK_SURFACE)),
    };
    let mut hear = |key, keeps_chords| {
        let focus = Hearer {
            at: Some((SESSION, SESSION_SURFACE)),
            keeps_chords,
            ..Hearer::default()
        };
        let pressed = Input::Key(Keystroke {
            key: Some(key),
            pressed: true,
            repeat: false,
            evdev: None,
            text: None,
        });
        let pressed = to(ROOT, Surface::Root(0), pressed, CTRL);
        let heard = keys.hand(None, ROOT, hands.clone(), focus, vec![pressed], None);
        heard.last().map(|delivery| delivery.target)
    };
    assert_eq!(hear(Key::W, false), Some(DOCK));
    assert_eq!(hear(Key::W, true), Some(SESSION));
    assert_eq!(hear(Key::Tab, true), Some(DOCK));
}

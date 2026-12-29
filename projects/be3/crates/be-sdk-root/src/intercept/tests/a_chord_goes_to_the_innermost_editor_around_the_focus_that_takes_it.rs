use super::*;

const WORKSPACE: LayerId = LayerId(5);
const TEXT: LayerId = LayerId(6);

/// A text in a workspace of the session's desktop: a chord both take is the workspace's, and one
/// only the desktop takes the desktop's. A terminal there keeps Ctrl with a letter, though not
/// Ctrl+Tab nor what has Super.
#[test]
fn a_chord_goes_to_the_innermost_editor_around_the_focus_that_takes_it() {
    const LOGO: Modifiers = Modifiers {
        logo: true,
        ..Modifiers::NONE
    };
    let screen = |surface| Surface::Screen {
        instance: 3,
        surface,
    };
    let hands = HandsTo {
        editors: vec![
            Some(Handed::Screen(WORKSPACE, screen(2))),
            Some(Handed::Screen(SESSION, SESSION_SURFACE)),
        ],
        by: None,
    };
    let taker = |keeps_chords, key, held| {
        let mut keys = Intercepting {
            editors: vec![
                taking(&[(Key::K, CTRL)]),
                taking(&[(Key::K, CTRL), (Key::Tab, CTRL), (Key::Tab, LOGO)]),
            ],
            ..Intercepting::default()
        };
        let focus = Hearer {
            at: Some((TEXT, screen(4))),
            keeps_chords,
            ..Hearer::default()
        };
        let press = Input::Key(Keystroke {
            key: Some(key),
            pressed: true,
            repeat: false,
            evdev: None,
            text: None,
        });
        let routed = vec![to(ROOT, Surface::Root(0), press, held)];
        let heard = keys.hand(None, ROOT, hands.clone(), focus, routed, None);
        heard.last().map(|delivery| delivery.target)
    };
    assert_eq!(taker(false, Key::K, CTRL), Some(WORKSPACE));
    assert_eq!(taker(false, Key::Tab, CTRL), Some(SESSION));
    assert_eq!(taker(true, Key::K, CTRL), Some(TEXT));
    assert_eq!(taker(true, Key::Tab, CTRL), Some(SESSION));
    assert_eq!(taker(true, Key::Tab, LOGO), Some(SESSION));
}

use super::*;

const DOCK: LayerId = LayerId(4);
const DOCK_SURFACE: Surface = Surface::Root(2);

const ALT: Modifiers = Modifiers {
    alt: true,
    ..Modifiers::NONE
};

/// Who hears `key` with `held`, which an editor around the focus takes, or the root's `dock`, while
/// a terminal has the keyboard, or another view.
fn hears(dock: bool, terminal: bool, chord: (Key, Modifiers)) -> Option<LayerId> {
    let focus = Hearer {
        at: Some((PROGRAM, PROGRAM_SURFACE)),
        keeps_chords: terminal,
        ..Hearer::default()
    };
    heard_with(dock, focus, chord)
}

fn heard_with(dock: bool, focus: Hearer, (key, held): (Key, Modifiers)) -> Option<LayerId> {
    let mut keys = Intercepting::default();
    match dock {
        true => {
            keys.by = Some(Interceptor {
                layer: DOCK,
                surface: DOCK_SURFACE,
                chords: vec![KeyChord::new(key, held)],
                handles_back: false,
                carries: false,
                holds_back: false,
            });
        }
        false => keys.editors = vec![taking(&[(key, held)])],
    }
    let hands = HandsTo {
        editors: vec![Some(Handed::Screen(SESSION, SESSION_SURFACE))],
        by: Some(Handed::Screen(DOCK, DOCK_SURFACE)),
    };
    let press = Input::Key(Keystroke {
        key: Some(key),
        pressed: true,
        repeat: false,
        evdev: None,
        text: None,
    });
    let routed = vec![to(ROOT, Surface::Root(0), press, held)];
    let heard = keys.hand(None, ROOT, hands, focus, routed, None);
    heard.last().map(|delivery| delivery.target)
}

#[test]
fn a_terminal_keeps_what_a_program_in_it_can_be_sent() {
    let letter = (Key::W, CTRL);
    let arrow = (Key::ArrowLeft, CTRL);
    let function = (Key::F10, ALT);
    let page = (Key::PageDown, CTRL);
    let window = (Key::F4, ALT);
    let switch = (Key::Tab, CTRL);
    let back = (Key::Tab, CTRL_SHIFT);

    for chord in [letter, arrow, function, page, switch] {
        assert_eq!(hears(false, false, chord), Some(SESSION), "{chord:?}");
        assert_eq!(hears(true, false, chord), Some(DOCK), "{chord:?}");
    }
    for chord in [letter, arrow, function, page] {
        assert_eq!(hears(false, true, chord), Some(PROGRAM), "{chord:?}");
    }
    assert_eq!(hears(true, true, letter), Some(PROGRAM));
    for chord in [page, window, switch, back] {
        assert_eq!(hears(true, true, chord), Some(DOCK), "{chord:?}");
    }
    for chord in [switch, back] {
        assert_eq!(hears(false, true, chord), Some(SESSION), "{chord:?}");
    }

    // It goes by a word in a text with a caret too.
    let word = (Key::ArrowLeft, ALT);
    let text = Hearer {
        at: Some((PROGRAM, PROGRAM_SURFACE)),
        caret: true,
        ..Hearer::default()
    };
    assert_eq!(hears(true, false, word), Some(DOCK));
    assert_eq!(hears(true, true, word), Some(PROGRAM));
    assert_eq!(heard_with(true, text, word), Some(PROGRAM));
}

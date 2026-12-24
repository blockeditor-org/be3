use super::*;

/// Escape is a program's own, except while something is carried in the root's dock, which it
/// puts down.
#[test]
fn escape_puts_down_what_is_carried_past_a_view_that_wants_every_key() {
    const DOCK: LayerId = LayerId(4);
    const DOCK_SURFACE: Surface = Surface::Root(2);
    let mut keys = intercepting();
    let every_key = Hearer {
        at: Some((PROGRAM, PROGRAM_SURFACE)),
        every_key: true,
        holds_pointer: false,
    };
    let mut escape = |chords| {
        keys.by = Some(Interceptor {
            layer: DOCK,
            surface: DOCK_SURFACE,
            chords,
            handles_back: false,
        });
        let press = Input::Key(Keystroke {
            key: Some(Key::Escape),
            pressed: true,
            repeat: false,
            evdev: None,
            text: None,
        });
        let hands = HandsTo {
            screen: None,
            by: Some(Handed::Screen(DOCK, DOCK_SURFACE)),
        };
        let routed = vec![to(ROOT, Surface::Root(0), press, Modifiers::NONE)];
        let heard = keys.hand(None, ROOT, hands, every_key, routed, None);
        heard.last().map(|delivery| delivery.target)
    };
    let tab = KeyChord::new(Key::Tab, CTRL);
    assert_eq!(escape(vec![tab]), Some(PROGRAM));
    let carrying = vec![tab, KeyChord::new(Key::Escape, Modifiers::NONE)];
    assert_eq!(escape(carrying), Some(DOCK));
}

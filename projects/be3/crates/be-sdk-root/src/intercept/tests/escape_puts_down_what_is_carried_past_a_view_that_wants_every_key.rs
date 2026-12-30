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
        keeps_chords: false,
        caret: false,
        holds_pointer: false,
    };
    let mut escape = |carries| {
        keys.by = Some(Interceptor {
            layer: DOCK,
            surface: DOCK_SURFACE,
            chords: vec![KeyChord::new(Key::Escape, Modifiers::NONE)],
            handles_back: false,
            carries,
            holds_back: false,
        });
        let press = Input::Key(Keystroke {
            key: Some(Key::Escape),
            pressed: true,
            repeat: false,
            evdev: None,
            text: None,
        });
        let hands = HandsTo {
            editors: Vec::new(),
            by: Some(Handed::Screen(DOCK, DOCK_SURFACE)),
        };
        let routed = vec![to(ROOT, Surface::Root(0), press, Modifiers::NONE)];
        let heard = keys.hand(None, ROOT, hands, every_key, routed, None);
        heard.last().map(|delivery| delivery.target)
    };
    assert_eq!(escape(false), Some(PROGRAM), "an Escape of its own");
    assert_eq!(escape(true), Some(DOCK));
}

use super::*;

const DOCK: LayerId = LayerId(4);
const DOCK_SURFACE: Surface = Surface::Root(2);

/// Ctrl+Tab, which the dock and the session both take, goes to the dock, and what the session
/// alone takes to the session.
#[test]
fn a_chord_the_roots_dock_takes_goes_to_it_before_the_session() {
    let mut keys = intercepting();
    keys.by = Some(Interceptor {
        layer: DOCK,
        surface: DOCK_SURFACE,
        chords: vec![KeyChord::new(Key::Tab, CTRL)],
        handles_back: false,
        carries: false,
        holds_back: false,
    });
    let hands = HandsTo {
        editors: vec![Some(Handed::Screen(SESSION, SESSION_SURFACE))],
        by: Some(Handed::Screen(DOCK, DOCK_SURFACE)),
    };
    let mut hear =
        |pressed, modifiers| {
            let pressed = to(ROOT, Surface::Root(0), tab(pressed), modifiers);
            let heard = keys.hand(
                None,
                ROOT,
                hands.clone(),
                Hearer::default(),
                vec![pressed],
                None,
            );
            assert!(heard.iter().any(|delivery| matches!(
                delivery.input,
                Input::InterceptedKey { key: Key::Tab, .. }
            )));
            heard.last().map(|delivery| delivery.target)
        };
    assert_eq!(hear(true, CTRL), Some(DOCK));
    assert_eq!(hear(false, CTRL), Some(DOCK), "its release");
    assert_eq!(hear(true, CTRL_SHIFT), Some(SESSION));
}

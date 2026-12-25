use be_lib_ui_types::input::Input;

use super::*;

const EDITOR: LayerId = LayerId(1);

/// A window an app opens while the session is locked, which asks for the keyboard.
const WINDOW: LayerId = LayerId(2);

const LOCK: LayerId = LayerId(3);

/// Draws `layers`, bottom first, all the root's own to have it answered what they hear, the lock
/// screen capturing presses.
fn draw(embedding: &mut Embedding, layers: &[LayerId]) {
    let layers = layers
        .iter()
        .map(|id| Layer {
            id: *id,
            surface: Surface::Root(id.0 as u32),
            input: LayerInput {
                captures: *id == LOCK,
                ..LayerInput::default()
            },
            ..shown_at((0.0, 0.0), 1.0)
        })
        .collect();
    let _ = embedding.drew(LayerList {
        windows: vec![WindowLayers {
            window: None,
            layers,
        }],
    });
}

/// The layers `typed` reaches.
fn typed(embedding: &mut Embedding) -> Vec<LayerId> {
    let events = input::encode(&[Input::Text("hunter2".to_owned()).into()]);
    let routed = embedding
        .input(None, 1.0, &events)
        .expect("the input decodes");
    let own = routed.own.iter();
    own.map(|delivery| delivery.target).collect()
}

#[test]
fn a_window_that_asks_for_the_keyboard_while_locked_has_it_only_once_unlocked() {
    let mut embedding = Embedding::new(LayerId(0));
    draw(&mut embedding, &[EDITOR]);
    let _ = embedding.focus(None, Some(EDITOR));
    draw(&mut embedding, &[EDITOR, LOCK]);

    draw(&mut embedding, &[EDITOR, WINDOW, LOCK]);
    let _ = embedding.key_windows(vec![WINDOW]);
    assert_eq!(typed(&mut embedding), [LOCK], "what is typed is a password");

    draw(&mut embedding, &[EDITOR, WINDOW]);
    let _ = embedding.key_windows(vec![WINDOW]);
    assert_eq!(typed(&mut embedding), [WINDOW], "unlocked, it has it");

    // Closed while the session is locked again, it leaves it to what had it before.
    draw(&mut embedding, &[EDITOR, WINDOW, LOCK]);
    draw(&mut embedding, &[EDITOR, LOCK]);
    let _ = embedding.key_windows(Vec::new());
    assert_eq!(typed(&mut embedding), [LOCK]);
    draw(&mut embedding, &[EDITOR]);
    assert_eq!(typed(&mut embedding), [EDITOR]);
}

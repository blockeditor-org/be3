use be_lib_ui_types::input::{BackGesture, Input, Key, Modifiers};

use super::*;

const DOCK: LayerId = LayerId(4);

/// Which of the root's surfaces the system's back lands on, with its dock over its own layer.
fn back(handles_back: bool, carries: bool) -> Vec<LayerId> {
    let mut embedding = Embedding::new(LayerId(0));
    let own = |id, surface| Layer {
        id,
        surface: Surface::Root(surface),
        ..shown_at((0.0, 0.0), 1.0)
    };
    let _ = embedding.drew(LayerList {
        windows: vec![WindowLayers {
            window: None,
            layers: vec![own(LayerId(0), 0), own(DOCK, 2)],
        }],
    });
    embedding.intercept_by(Some(Interceptor {
        layer: DOCK,
        surface: Surface::Root(2),
        chords: vec![KeyChord::new(Key::Escape, Modifiers::NONE)],
        handles_back,
        carries,
        holds_page: false,
    }));
    let events = input::encode(&[Input::Back(BackGesture::Invoked).into()]);
    let routed = embedding
        .input(None, 1.0, &events)
        .expect("the input decodes");
    let own = routed.own.iter();
    own.map(|delivery| delivery.target).collect()
}

#[test]
fn the_systems_back_goes_to_the_roots_dock_while_it_goes_back() {
    assert_eq!(
        back(true, false),
        [DOCK],
        "one page of it shows, over another"
    );
    let nowhere = "it has nowhere to go back to, though it takes Escape";
    assert_eq!(back(false, false), [LayerId(0)], "{nowhere}");
    assert_eq!(back(false, true), [DOCK], "it puts down what it carries");
}

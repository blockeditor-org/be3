use be_lib_ui_types::input::{BackGesture, Input};

use super::*;

const LOCK: LayerId = LayerId(3);

/// Which of the root's surfaces the system's back lands on, with the lock screen over its own
/// layer while `locked`.
fn back(locked: bool) -> Vec<LayerId> {
    let mut embedding = Embedding::new(LayerId(0));
    let mut layers = vec![Layer {
        id: LayerId(0),
        surface: Surface::Root(0),
        ..shown_at((0.0, 0.0), 1.0)
    }];
    if locked {
        layers.push(Layer {
            id: LOCK,
            surface: Surface::Root(3),
            input: LayerInput {
                captures: true,
                ..LayerInput::default()
            },
            ..shown_at((0.0, 0.0), 1.0)
        });
    }
    let _ = embedding.drew(LayerList {
        windows: vec![WindowLayers {
            window: None,
            layers,
        }],
    });
    let events = input::encode(&[Input::Back(BackGesture::Invoked).into()]);
    let routed = embedding
        .input(None, 1.0, &events)
        .expect("the input decodes");
    let own = routed.own.iter();
    own.map(|delivery| delivery.target).collect()
}

#[test]
fn the_systems_back_reaches_nothing_beneath_the_lock_screen() {
    assert_eq!(
        back(false),
        [LayerId(0)],
        "the root's, to stop a presentation"
    );
    assert_eq!(back(true), [LOCK]);
}

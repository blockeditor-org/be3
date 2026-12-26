use be_lib_ui_types::input::{BackEdge, BackGesture, Input};

use super::*;

const OWN: LayerId = LayerId(0);
const DOCK: LayerId = LayerId(4);
const LOCK: LayerId = LayerId(5);

const STARTED: BackGesture = BackGesture::Started {
    edge: BackEdge::Left,
};

/// The root's dock over its own layer, going back while `handles_back`, under the lock screen
/// while `locked`.
fn draw(embedding: &mut Embedding, handles_back: bool, locked: bool) {
    let own = |id, surface| Layer {
        id,
        surface: Surface::Root(surface),
        ..shown_at((0.0, 0.0), 1.0)
    };
    let mut layers = vec![own(OWN, 0), own(DOCK, 2)];
    if locked {
        layers.push(Layer {
            input: LayerInput {
                captures: true,
                ..LayerInput::default()
            },
            ..own(LOCK, 3)
        });
    }
    let _ = embedding.drew(LayerList {
        windows: vec![WindowLayers {
            window: None,
            layers,
        }],
    });
    embedding.intercept_by(Some(Interceptor {
        layer: DOCK,
        surface: Surface::Root(2),
        chords: Vec::new(),
        handles_back,
        carries: false,
        holds_page: false,
    }));
}

/// Where each phase of `gestures` lands.
fn back(embedding: &mut Embedding, gestures: &[BackGesture]) -> Vec<(LayerId, BackGesture)> {
    let events: Vec<_> = gestures
        .iter()
        .map(|gesture| Input::Back(*gesture).into())
        .collect();
    let routed = embedding
        .input(None, 1.0, &input::encode(&events))
        .expect("the input decodes");
    let landed = routed.own.iter();
    landed
        .filter_map(|delivery| match delivery.input {
            Input::Back(gesture) => Some((delivery.target, gesture)),
            _ => None,
        })
        .collect()
}

#[test]
fn all_of_a_back_gesture_goes_where_its_start_went() {
    let moved = BackGesture::Progressed(0.5);
    let (cancelled, invoked) = (BackGesture::Cancelled, BackGesture::Invoked);
    let mut embedding = Embedding::new(OWN);

    draw(&mut embedding, true, false);
    assert_eq!(back(&mut embedding, &[STARTED]), [(DOCK, STARTED)]);
    draw(&mut embedding, false, false);
    assert_eq!(
        back(&mut embedding, &[moved, cancelled]),
        [(DOCK, moved), (DOCK, cancelled)],
        "the dock hears the rest of its gesture, though it no longer goes back"
    );
    assert_eq!(
        back(&mut embedding, &[invoked]),
        [(OWN, invoked)],
        "the next goes where back goes then"
    );

    assert_eq!(back(&mut embedding, &[STARTED]), [(OWN, STARTED)]);
    draw(&mut embedding, true, false);
    assert_eq!(
        back(&mut embedding, &[moved, invoked]),
        [(OWN, moved), (OWN, invoked)],
        "what comes to go back during a gesture takes none of it"
    );

    assert_eq!(back(&mut embedding, &[STARTED]), [(DOCK, STARTED)]);
    assert_eq!(
        back(&mut embedding, &[STARTED]),
        [(DOCK, cancelled), (DOCK, STARTED)],
        "a gesture whose end never came ends as another starts"
    );
    draw(&mut embedding, true, true);
    assert_eq!(
        back(&mut embedding, &[moved, invoked]),
        [(DOCK, cancelled), (LOCK, moved), (LOCK, invoked)],
        "the screen locking during a gesture takes it from what is beneath"
    );
    assert_eq!(back(&mut embedding, &[STARTED]), [(LOCK, STARTED)]);
}

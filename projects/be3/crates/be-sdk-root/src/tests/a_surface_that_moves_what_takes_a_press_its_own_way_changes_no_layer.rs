use be_lib_ui_types::input::{Input, PointerButton};

use super::*;
use crate::changes::changes;

const FOCUSED: LayerId = LayerId(0);
const SHEET: LayerId = LayerId(3);

/// Of the root's own.
fn layer(id: LayerId) -> Layer {
    Layer {
        id,
        surface: Surface::Root(id.0 as u32),
        ..shown_at((0.0, 0.0), 1.0)
    }
}

/// A sheet the root draws goes up with the rows that leave the keyboard where it is: a press goes by
/// where they are now, while nothing is settled anew for it, nor any layer sent to its host.
#[test]
fn a_surface_that_moves_what_takes_a_press_its_own_way_changes_no_layer() {
    let mut embedding = Embedding::new(FOCUSED);
    let drew = |embedding: &mut Embedding, at: f32| {
        let rows = Rect::from_min_size(pos2(0.0, at), vec2(640.0, 100.0));
        embedding.own_surfaces(vec![OwnShown {
            surface: SHEET.0 as u32,
            serial: 1,
            handles_back: false,
            presses: PressAreas {
                claims: Vec::new(),
                keeps_focus: vec![rows],
            },
        }]);
        embedding.drew(LayerList {
            windows: vec![WindowLayers {
                window: None,
                layers: vec![layer(FOCUSED), layer(SHEET)],
            }],
        })
    };
    assert!(drew(&mut embedding, 300.0).layers.is_some());
    embedding.focus(None, Some(FOCUSED));
    drew(&mut embedding, 300.0);
    let before = changes();
    assert!(drew(&mut embedding, 200.0).layers.is_none());
    assert_eq!(changes(), before);

    let mut press = |at: f32| {
        let pos = pos2(10.0, at);
        let button = |pressed| Input::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
        };
        let events = [Input::PointerMoved(pos), button(true), button(false)];
        let events = input::encode(&events.map(Into::into));
        let routed = embedding.input(None, 1.0, &events);
        routed.expect("the input decodes");
        embedding.focused(None).map(|layer| layer.id)
    };
    assert_eq!(press(250.0), Some(FOCUSED), "on a row");
    assert_eq!(press(350.0), Some(SHEET), "where one was");
}

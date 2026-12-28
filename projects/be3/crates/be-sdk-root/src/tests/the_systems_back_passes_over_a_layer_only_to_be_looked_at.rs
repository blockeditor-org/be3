use be_lib_ui_types::input::{BackGesture, Input};

use super::*;

/// The page a pane left has the host's menu open, which goes back.
#[test]
fn the_systems_back_passes_over_a_layer_only_to_be_looked_at() {
    let lands = |inert: bool| {
        let mut embedding = Embedding::new(LayerId(0));
        embedding.own_surfaces = vec![OwnShown {
            surface: 7,
            handles_back: true,
            presses: PressAreas::default(),
            serial: 0,
        }];
        let own = |id, surface| Layer {
            id,
            surface: Surface::Root(surface),
            ..shown_at((0.0, 0.0), 1.0)
        };
        let mut menu = own(LayerId(5), 7);
        menu.input.placer = Some(LayerId(0));
        menu.input.inert = inert;
        let _ = embedding.drew(LayerList {
            windows: vec![WindowLayers {
                window: None,
                layers: vec![own(LayerId(0), 0), menu],
            }],
        });
        let events = input::encode(&[Input::Back(BackGesture::Invoked).into()]);
        let routed = embedding
            .input(None, 1.0, &events)
            .expect("the input decodes");
        let own = routed.own.iter();
        own.map(|delivery| delivery.target).collect::<Vec<_>>()
    };
    assert_eq!(lands(false), [LayerId(5)]);
    assert_eq!(lands(true), [LayerId(0)]);
}

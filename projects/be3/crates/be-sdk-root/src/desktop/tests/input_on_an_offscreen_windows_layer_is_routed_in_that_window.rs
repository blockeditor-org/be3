use super::*;

#[test]
fn input_on_an_offscreen_windows_layer_is_routed_in_that_window() {
    // The offscreen window is drawn at 2 pixels a point, and shown at (300, 100) of the host's
    // window at its size in pixels: what lands on it is hit over the layers the root drew in it.
    const OFFSCREEN: u64 = 5;
    let mut embedding = Embedding::new(LayerId(1));
    embedding.show_offscreen(vec![(OFFSCREEN, 2.0)]);
    let _ = embedding.drew(LayerList {
        windows: vec![
            window(
                None,
                vec![layer(2, Surface::Offscreen(OFFSCREEN), (300.0, 100.0))],
            ),
            window(
                Some(OFFSCREEN),
                vec![layer(3, Surface::Root(3), (10.0, 0.0))],
            ),
        ],
    });
    let routed = embedding
        .input(None, 1.0, &encoded(press((360.0, 140.0))))
        .expect("the input decodes");
    let own: Vec<_> = routed
        .own
        .iter()
        .map(|delivery| (delivery.target, delivery.input.clone()))
        .collect();
    assert!(
        own.contains(&(LayerId(3), press((20.0, 20.0)))),
        "the press is where the window's layers show it: {own:?}"
    );
    assert_eq!(
        routed.pressed.last().map(|pressed| pressed.layer),
        Some(LayerId(3))
    );
}

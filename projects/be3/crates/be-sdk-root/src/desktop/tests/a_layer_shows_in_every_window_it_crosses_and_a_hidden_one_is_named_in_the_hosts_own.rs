use super::*;

#[test]
fn a_layer_shows_in_every_window_it_crosses_and_a_hidden_one_is_named_in_the_hosts_own() {
    let mut desktop = Desktop::default();
    let mut hidden = layer(4, Surface::Root(4), (900.0, 0.0));
    hidden.shown = false;
    let list = LayerList {
        windows: vec![
            window(
                None,
                vec![
                    layer(1, Surface::Root(1), (0.0, 0.0)),
                    layer(2, Surface::Root(2), (700.0, 50.0)),
                    layer(3, Surface::Root(3), (900.0, 50.0)),
                    hidden,
                ],
            ),
            window(Some(9), vec![layer(5, Surface::Root(5), (0.0, 0.0))]),
        ],
    };
    assert_eq!(desktop.spread(&list), list, "one window shows it as it is");

    desktop.show_in(side_by_side());
    let spread: Vec<_> = desktop
        .spread(&list)
        .windows
        .iter()
        .map(|window| {
            let layers: Vec<_> = window
                .layers
                .iter()
                .map(|layer| (layer.id.0, layer.transform.x, layer.transform.y))
                .collect();
            (window.window.map(WindowId::raw), layers)
        })
        .collect();
    assert_eq!(
        spread,
        [
            (None, vec![(1, 0.0, 0.0), (2, 700.0, 50.0), (4, 900.0, 0.0)]),
            (Some(SECOND), vec![(2, -100.0, 50.0), (3, 100.0, 50.0)]),
            (Some(9), vec![(5, 0.0, 0.0)]),
        ],
        "each window shows what is over its display, in its own points"
    );
}

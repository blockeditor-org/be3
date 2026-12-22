use super::*;

#[test]
fn input_on_any_display_is_routed_as_one_desktop() {
    let mut embedding = Embedding::new(LayerId(1));
    embedding.show_in(side_by_side());
    let _ = embedding.drew(LayerList {
        windows: vec![window(
            None,
            vec![
                layer(1, Surface::Root(1), (0.0, 0.0)),
                layer(2, Surface::Root(2), (700.0, 50.0)),
            ],
        )],
    });

    // The second display's top left is 100 points into the layer crossing onto it. Its window
    // tells its input in its own pixels, two to a point.
    let mut heard = |window, input| {
        let routed = embedding
            .input(
                window,
                if window.is_some() { 2.0 } else { 1.0 },
                &encoded(input),
            )
            .expect("the input decodes");
        let own: Vec<_> = routed
            .own
            .into_iter()
            .map(|delivery| (delivery.target.0, delivery.input))
            .collect();
        own
    };
    let _ = heard(None, Input::Focus(true));
    let pressed = heard(Some(SECOND), press((20.0, 120.0)));
    assert!(pressed.contains(&(2, press((110.0, 10.0)))), "{pressed:?}");
    assert!(pressed.contains(&(2, Input::Focus(true))), "{pressed:?}");

    // The keyboard crosses to the second's window, which says so before or after the first says
    // it lost it: the layer keeps it.
    let _ = heard(Some(SECOND), Input::Focus(true));
    assert_eq!(heard(None, Input::Focus(false)), []);
    // So with the pointer, which the first's window says left it.
    assert_eq!(heard(None, Input::PointerLeft), []);
    let lost = heard(Some(SECOND), Input::Focus(false));
    assert_eq!(lost, [(2, Input::Focus(false))]);
}

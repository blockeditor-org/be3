use super::*;

#[test]
fn a_program_window_hands_its_placer_only_a_press_it_still_holds() {
    let window = LayerId(2);
    let mut windows = Windows::new(ROOT);
    let placed = LayerInput {
        placer: Some(ROOT),
        ..LayerInput::default()
    };
    windows.drew(LayerList {
        windows: vec![WindowLayers {
            window: None,
            layers: vec![
                layer(ROOT, Surface::Root(0), 0.0),
                Layer {
                    input: placed,
                    ..layer(window, Surface::Host(5), 0.0)
                },
            ],
        }],
    });
    let mut handed = |pressed| {
        windows.route(None, vec![button(50.0, pressed).into()]);
        (windows.hand_over(window, ROOT).into_iter())
            .map(|delivery| delivery.target)
            .collect::<Vec<_>>()
    };
    assert!(
        handed(true).contains(&ROOT),
        "the press goes on in its placer"
    );
    assert_eq!(handed(false), [], "one let go of does not");
    // Nor does a later press go the same way unasked, or an ask come late for it.
    windows.route(None, vec![button(50.0, true).into()]);
    windows.route(None, vec![button(50.0, false).into()]);
    assert_eq!(windows.hand_over(window, ROOT), []);
}

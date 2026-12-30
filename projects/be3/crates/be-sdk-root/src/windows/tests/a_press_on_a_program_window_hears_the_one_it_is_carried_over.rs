use super::*;

#[test]
fn a_press_on_a_program_window_hears_the_one_it_is_carried_over() {
    // Two program windows side by side: a press on the left one holds the pointer, which then
    // moves over the right one. The left one hears the move in its own pixels, past its edge, and
    // that it is over the right one, so a drag its program began enters that; back over itself,
    // it hears it over none.
    let left = LayerId(2);
    let right = LayerId(3);
    let mut windows = Windows::new(ROOT);
    windows.drew(LayerList {
        windows: vec![WindowLayers {
            window: None,
            layers: vec![
                layer(ROOT, Surface::Root(0), 0.0),
                layer(left, Surface::Host(5), 0.0),
                layer(right, Surface::Host(6), 100.0),
            ],
        }],
    });
    windows.route(None, vec![button(50.0, true).into()]);
    let moved = |windows: &mut Windows, x: f32| {
        windows
            .route(None, vec![Input::PointerMoved(pos2(x, 50.0)).into()])
            .into_iter()
            .find(|delivery| delivery.target == left)
            .map(|delivery| (delivery.over, delivery.input))
    };
    assert_eq!(
        moved(&mut windows, 130.0),
        Some((
            Some((Surface::Host(6), pos2(30.0, 50.0))),
            Input::PointerMoved(pos2(130.0, 50.0))
        )),
        "over the right window"
    );
    assert_eq!(
        moved(&mut windows, 60.0),
        Some((None, Input::PointerMoved(pos2(60.0, 50.0)))),
        "back over itself"
    );
    // A finger's too.
    let finger = |phase, x: f32| Input::Touch {
        id: be_lib_ui_types::input::TouchId {
            device: 0,
            finger: 1,
        },
        phase,
        pos: pos2(x, 50.0),
        force: None,
    };
    use be_lib_ui_types::input::TouchPhase;
    windows.route(None, vec![button(60.0, false).into()]);
    windows.route(None, vec![finger(TouchPhase::Start, 50.0).into()]);
    let over: Vec<_> = windows
        .route(None, vec![finger(TouchPhase::Move, 130.0).into()])
        .into_iter()
        .map(|delivery| (delivery.target, delivery.over))
        .collect();
    assert_eq!(over, [(left, Some((Surface::Host(6), pos2(30.0, 50.0))))]);
}

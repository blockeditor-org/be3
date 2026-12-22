use super::*;

#[test]
fn a_pen_carries_until_it_lifts() {
    let test = canvas_with_editor();
    let mut router = Router::new(ROOT);
    let pen = |phase, x, y| Input::Pen {
        phase,
        pos: pos2(x, y),
        pen: be_lib_ui_types::input::Pen::default(),
    };
    router.route(
        &test,
        pen(PenPhase::Down(PointerButton::Primary), 250.0, 250.0),
    );
    router.start_drag(&test, EDITOR, Pointer::Pen);
    router.route(&test, pen(PenPhase::Move, 150.0, 150.0));
    assert_eq!(router.carried_at(), Some(pos2(150.0, 150.0)));
    assert_eq!(
        router.route(
            &test,
            pen(PenPhase::Up(PointerButton::Primary), 150.0, 150.0)
        ),
        vec![Routed::Drag {
            target: CANVAS,
            drag: Drag::Dropped {
                at: pos2(50.0, 50.0),
                from: EDITOR,
            },
        }]
    );
    assert!(!router.carrying());
}

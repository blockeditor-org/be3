use super::*;

#[test]
fn a_finger_carries_on_its_own_while_another_lands() {
    let test = canvas_with_editor();
    let mut router = Router::new(ROOT);
    let first = Pointer::Touch(TouchId {
        device: 0,
        finger: 1,
    });
    router.route(&test, touch(1, TouchPhase::Start, 250.0, 250.0));
    assert!(
        router.start_drag(&test, EDITOR, Pointer::Mouse).is_empty(),
        "the mouse holds no press"
    );
    assert_eq!(
        router.start_drag(&test, EDITOR, first),
        vec![
            Routed::Input {
                target: EDITOR,
                input: touch(1, TouchPhase::Cancel, 50.0, 50.0),
            },
            Routed::Drag {
                target: EDITOR,
                drag: Drag::Over(pos2(50.0, 50.0)),
            },
        ],
        "only the finger that carries ends in the surface it pressed"
    );
    assert_eq!(
        router.route(&test, touch(2, TouchPhase::Start, 260.0, 260.0)),
        vec![Routed::Input {
            target: EDITOR,
            input: touch(2, TouchPhase::Start, 60.0, 60.0),
        }],
        "another finger presses on its own"
    );
    assert_eq!(
        router.route(&test, touch(1, TouchPhase::Move, 150.0, 150.0)),
        vec![
            Routed::Drag {
                target: EDITOR,
                drag: Drag::Left,
            },
            Routed::Drag {
                target: CANVAS,
                drag: Drag::Over(pos2(50.0, 50.0)),
            },
        ]
    );
    assert_eq!(router.carried_at(), Some(pos2(150.0, 150.0)));
    router.route(&test, touch(2, TouchPhase::End, 260.0, 260.0));
    assert!(router.carrying(), "the other finger's release drops nothing");
    assert_eq!(
        router.route(&test, touch(1, TouchPhase::End, 150.0, 150.0)),
        vec![Routed::Drag {
            target: CANVAS,
            drag: Drag::Dropped {
                at: pos2(50.0, 50.0),
                from: EDITOR,
            },
        }]
    );
    assert!(!router.carrying());

    router.route(&test, touch(1, TouchPhase::Start, 250.0, 250.0));
    router.start_drag(&test, EDITOR, first);
    assert_eq!(
        router.route(&test, touch(1, TouchPhase::Cancel, 250.0, 250.0)),
        vec![Routed::Drag {
            target: EDITOR,
            drag: Drag::Left,
        }],
        "a cancelled finger drops nothing"
    );
    assert!(!router.carrying());
}

use super::*;

/// Files dragged over the window from outside it are over the surface the mouse is on already,
/// follow it, and hear no release of the window's own: whoever reports them says when they are
/// let go of. The surfaces hear no moves meanwhile, and Escape puts them down.
#[test]
fn what_comes_from_outside_is_carried_with_no_press_until_it_is_let_go_of() {
    let test = canvas_with_editor();
    let mut router = Router::new(ROOT);
    let drag = |target, drag| Routed::Drag { target, drag };
    router.route(&test, Input::PointerMoved(pos2(250.0, 250.0)));

    let [
        Routed::Drag {
            target: EDITOR,
            drag: Drag::Over(_),
        },
    ] = router.carry_in(&test)[..]
    else {
        panic!("they are over what the mouse is on");
    };
    assert!(router.carry_in(&test).is_empty(), "they are carried once");
    assert_eq!(
        router.route(&test, Input::PointerMoved(pos2(150.0, 150.0))),
        [
            drag(EDITOR, Drag::Left),
            drag(CANVAS, Drag::Over(pos2(50.0, 50.0))),
        ]
    );
    assert!(router.route(&test, press(150.0, 150.0, true)).is_empty());
    assert!(router.route(&test, press(150.0, 150.0, false)).is_empty());
    assert!(router.carrying());
    assert_eq!(
        router.drop_carried(&test),
        [drag(CANVAS, Drag::Dropped(pos2(50.0, 50.0)))]
    );
    assert!(!router.carrying());

    router.carry_in(&test);
    assert_eq!(router.put_down(), [drag(CANVAS, Drag::Left)]);
    assert!(router.drop_carried(&test).is_empty(), "nothing is carried");
}

use super::*;

/// What blocks a surface may come from a finger, or while the mouse presses: the surface heard the
/// mouse before, so though it hears nothing meanwhile it is still told that the mouse left.
#[test]
fn a_surface_shut_out_after_it_heard_the_mouse_still_hears_it_left() {
    let page = canvas_with_editor();
    let left = Routed::Input {
        target: EDITOR,
        input: Input::PointerLeft,
    };

    let mut router = Router::new(ROOT);
    router.route(&page, Input::PointerMoved(pos2(250.0, 250.0)));
    router.route(&page, touch(1, TouchPhase::Start, 900.0, 900.0));
    router.unheard(EDITOR);
    let moved = router.route(&page, Input::PointerMoved(pos2(900.0, 900.0)));
    assert!(moved.contains(&left), "{moved:?}");

    let mut router = Router::new(ROOT);
    router.route(&page, press(250.0, 250.0, true));
    for input in [
        Input::PointerMoved(pos2(260.0, 250.0)),
        press(260.0, 250.0, false),
    ] {
        router.route(&page, input);
        router.unheard(EDITOR);
    }
    assert_eq!(router.rest(&page, &[EDITOR]), vec![left]);
}

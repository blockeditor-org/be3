use super::*;

#[test]
fn what_is_carried_goes_on_as_the_surface_it_came_from_goes() {
    let test = canvas_with_editor();
    let mut router = Router::new(ROOT);
    router.route(&test, Input::PointerMoved(pos2(250.0, 250.0)));
    router.route(&test, press(250.0, 250.0, true));
    router.start_drag(&test, Pointer::Mouse);
    router.went(EDITOR);
    router.route(&test, Input::PointerMoved(pos2(150.0, 150.0)));
    assert_eq!(router.carried_at(), Some(pos2(150.0, 150.0)));
    let dropped = router.route(&test, press(150.0, 150.0, false));
    assert!(
        dropped.contains(&Routed::Drag {
            target: CANVAS,
            drag: Drag::Dropped(pos2(50.0, 50.0)),
        }),
        "{dropped:?}"
    );
    assert!(!router.carrying());
}

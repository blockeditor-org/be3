use super::*;

#[test]
fn space_and_a_press_over_a_child_pans_the_camera() {
    let mut cameras = kept(PanMode::TwoFinger);
    let at = pos2(350.0, 250.0);
    route(&mut cameras, CHILD, space(true));
    route(&mut cameras, CHILD, Input::PointerMoved(at));
    assert!(
        route(
            &mut cameras,
            CHILD,
            button(at, PointerButton::Primary, true)
        )
        .is_empty()
    );
    assert!(route(&mut cameras, CHILD, Input::PointerMoved(pos2(380.0, 270.0))).is_empty());
    assert_eq!(
        shown(&mut cameras).map(|rect| rect.min),
        Some(pos2(130.0, 20.0))
    );
    assert!(
        route(
            &mut cameras,
            CHILD,
            button(pos2(380.0, 270.0), PointerButton::Primary, false)
        )
        .is_empty()
    );
    route(&mut cameras, CHILD, space(false));
    assert_eq!(
        route(
            &mut cameras,
            CHILD,
            button(at, PointerButton::Primary, true)
        )
        .len(),
        1,
        "without Space the child hears its press"
    );
    // An editor whose gestures are none pans with nothing.
    let mut cameras = kept(PanMode::None);
    route(
        &mut cameras,
        SCREEN,
        Input::PointerMoved(pos2(400.0, 300.0)),
    );
    assert_eq!(
        route(
            &mut cameras,
            SCREEN,
            button(pos2(400.0, 300.0), PointerButton::Middle, true)
        )
        .len(),
        1
    );
}

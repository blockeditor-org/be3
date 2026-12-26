use super::*;

#[test]
fn what_a_placed_child_asks_moves_the_camera_placing_it() {
    let mut cameras = kept(PanMode::TwoFinger);
    let child = EditorInstanceId(4);
    // A pan.
    keep(
        &mut cameras,
        vec![spec(PanMode::TwoFinger)],
        vec![(3, child, ViewChange::Pan(vec2(10.0, 0.0)))],
        &[1, 3],
    );
    assert_eq!(
        shown(&mut cameras).map(|rect| rect.min),
        Some(pos2(110.0, 0.0))
    );
    // A view of its own world, as large again, the corner of which it shows at (300, 200) in
    // the window moving to (250, 180): the camera's point there goes with it.
    keep(
        &mut cameras,
        vec![spec(PanMode::TwoFinger)],
        vec![(
            3,
            child,
            ViewChange::Show(ViewTarget {
                world: Pos2::ZERO,
                at: pos2(-50.0, -20.0),
                scale: Some(CHILD_VIEW.scale * 2.0),
            }),
        )],
        &[1, 3],
    );
    let zoomed = shown(&mut cameras).expect("the camera zooms");
    // (300, 200) was (190, 200) into the content.
    assert_eq!(zoomed.min + vec2(190.0, 200.0) * 2.0, pos2(250.0, 180.0));
    // Its press, handed over: the child hears it cancelled and the camera pans.
    let at = pos2(350.0, 250.0);
    assert_eq!(
        route(
            &mut cameras,
            CHILD,
            button(at, PointerButton::Primary, true)
        )
        .len(),
        1
    );
    let cancels = keep(
        &mut cameras,
        vec![spec(PanMode::TwoFinger)],
        vec![(3, child, ViewChange::PanDrag)],
        &[1, 3],
    );
    assert_eq!(cancels.len(), 1);
    assert_eq!(cancels[0].target, CHILD);
    assert!(route(&mut cameras, CHILD, Input::PointerMoved(pos2(360.0, 250.0))).is_empty());
    assert_eq!(
        shown(&mut cameras).map(|rect| rect.min),
        Some(zoomed.min + vec2(10.0, 0.0))
    );
    // What it asks for a fit is its own to ask as a view.
    keep(
        &mut cameras,
        vec![spec(PanMode::TwoFinger)],
        vec![(3, child, ViewChange::Fit)],
        &[1, 3],
    );
    assert_eq!(shown(&mut cameras), None);
}

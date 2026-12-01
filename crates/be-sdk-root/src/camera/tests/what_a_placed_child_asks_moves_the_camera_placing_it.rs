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
    assert_eq!(shown(&mut cameras).map(|rect| rect.min), Some(pos2(110.0, 0.0)));
    // A zoom about a point of its own view, which shows at (300, 200) in the window: the
    // camera's point there stays.
    keep(
        &mut cameras,
        vec![spec(PanMode::TwoFinger)],
        vec![(
            3,
            child,
            ViewChange::Zoom {
                factor: 2.0,
                anchor: Some(pos2(50.0, 50.0)),
            },
        )],
        &[1, 3],
    );
    let zoomed = shown(&mut cameras).expect("the camera zooms");
    // (350, 250) was (240, 250) into the content.
    assert_eq!(zoomed.min + vec2(240.0, 250.0) * 2.0, pos2(350.0, 250.0));
    // Its press, handed over: the child hears it cancelled and the camera pans.
    let at = pos2(350.0, 250.0);
    assert_eq!(
        route(&mut cameras, CHILD, button(at, PointerButton::Primary, true)).len(),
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
    // What it asks for a fit is its own to ask as moves.
    keep(
        &mut cameras,
        vec![spec(PanMode::TwoFinger)],
        vec![(3, child, ViewChange::Fit)],
        &[1, 3],
    );
    assert_eq!(shown(&mut cameras), None);
}

#[test]
fn a_placed_child_moves_its_placer_once_until_it_laid_out_with_the_move() {
    let mut cameras = kept(PanMode::TwoFinger);
    let child = EditorInstanceId(4);
    let layers = layers();
    let before = Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 50.0)));
    let ask = |cameras: &mut Cameras, laid: Option<Rect>| {
        cameras.keep(
            vec![spec(PanMode::TwoFinger)],
            vec![(3, child, ViewChange::Pan(vec2(10.0, 0.0)))],
            &[1, 3],
            |id| layers.iter().find(|layer| layer.id == id),
            move |_| laid,
        );
        shown(cameras).map(|rect| rect.min.x)
    };
    assert_eq!(ask(&mut cameras, before), Some(110.0));
    assert_eq!(ask(&mut cameras, before), None, "asked again before it saw the first");
    let after = Some(Rect::from_min_size(pos2(10.0, 0.0), vec2(100.0, 50.0)));
    assert_eq!(ask(&mut cameras, after), Some(120.0), "asked once it laid out with it");
}

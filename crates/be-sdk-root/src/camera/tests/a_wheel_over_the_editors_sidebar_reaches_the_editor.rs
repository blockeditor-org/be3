use super::*;

#[test]
fn a_wheel_over_the_editors_sidebar_reaches_the_editor() {
    let mut cameras = kept(PanMode::TwoFinger);
    let wheel = Input::Scroll(ScrollDelta::Pixels(vec2(0.0, -30.0)));
    // Over the sidebar, left of the content: the editor scrolls it.
    route(&mut cameras, SCREEN, Input::PointerMoved(pos2(50.0, 300.0)));
    let heard = route(&mut cameras, SCREEN, wheel.clone());
    assert_eq!(heard.len(), 1, "the sidebar hears the wheel");
    assert_eq!(shown(&mut cameras), None, "the camera stays");
    // Over the floating chrome on the content: the editor's too.
    route(&mut cameras, SCREEN, Input::PointerMoved(pos2(750.0, 20.0)));
    assert_eq!(route(&mut cameras, SCREEN, wheel.clone()).len(), 1);
    assert_eq!(shown(&mut cameras), None);
    // Over the content: the camera's.
    route(
        &mut cameras,
        SCREEN,
        Input::PointerMoved(pos2(400.0, 300.0)),
    );
    assert!(route(&mut cameras, SCREEN, wheel).is_empty());
    assert_eq!(
        shown(&mut cameras).map(|rect| rect.min),
        Some(pos2(100.0, -30.0)),
        "the camera pans by the wheel"
    );
}

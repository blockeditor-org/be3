use super::*;

#[test]
fn a_pan_ends_when_the_pointer_leaves_the_window() {
    let mut cameras = kept(PanMode::TwoFinger);
    let at = pos2(400.0, 300.0);
    route(&mut cameras, SCREEN, Input::PointerMoved(at));
    assert!(
        route(
            &mut cameras,
            SCREEN,
            button(at, PointerButton::Middle, true)
        )
        .is_empty()
    );
    route(&mut cameras, SCREEN, Input::PointerLeft);
    // Back over the window with the button up: the editor hears the pointer, nothing pans.
    assert_eq!(
        route(
            &mut cameras,
            SCREEN,
            Input::PointerMoved(pos2(450.0, 300.0))
        )
        .len(),
        1
    );
    assert_eq!(shown(&mut cameras), None);
}

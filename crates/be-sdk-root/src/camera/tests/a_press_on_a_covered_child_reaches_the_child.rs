use super::*;

#[test]
fn a_press_on_a_covered_child_reaches_the_child() {
    let mut cameras = kept(PanMode::OneFinger);
    let at = pos2(350.0, 250.0);
    route(&mut cameras, CHILD, Input::PointerMoved(at));
    let heard = route(
        &mut cameras,
        CHILD,
        button(at, PointerButton::Primary, true),
    );
    assert_eq!(heard.len(), 1, "the child hears its press");
    assert_eq!(heard[0].target, CHILD);
    assert_eq!(
        route(
            &mut cameras,
            CHILD,
            button(at, PointerButton::Primary, false)
        )
        .len(),
        1
    );
    assert_eq!(shown(&mut cameras), None);
    // Ctrl and the wheel over it zoom the camera about the pointer, where it is over the
    // camera's content rather than the child's.
    let mut wheel = to(CHILD, Input::Scroll(ScrollDelta::Pixels(vec2(0.0, 100.0))));
    wheel.modifiers.ctrl = true;
    let layers = layers();
    let heard = cameras.gestures(&wheel.input.clone(), vec![wheel], |id| {
        layers.iter().find(|layer| layer.id == id)
    });
    assert!(heard.is_empty());
    let zoomed = shown(&mut cameras).expect("the camera zooms");
    let factor = (100.0 * WHEEL_ZOOM).exp();
    // The point under the pointer stays: (350, 250) is (250, 250) into the content.
    let under = zoomed.min + vec2(250.0, 250.0) * factor;
    assert!((under - at).length() < 0.01, "{under:?}");
}

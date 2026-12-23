use super::*;

fn focus(target: u32, on: bool) -> Routed<u32> {
    Routed::Input {
        target,
        input: Input::Focus(on),
    }
}

/// A press answers as the finger lifts, so what that changes shows in the frame the focus moves
/// in, and a finger that comes to nothing leaves the focus where it was.
#[test]
fn a_finger_focuses_its_surface_as_it_lifts() {
    let test = canvas_with_editor();
    let mut router = Router::new(ROOT);
    router.focus(Some(CANVAS));

    router.route(&test, touch(1, TouchPhase::Start, 250.0, 250.0));
    assert_eq!(router.focused(), Some(CANVAS), "it only landed");
    let lifted = router.route(&test, touch(1, TouchPhase::End, 250.0, 250.0));
    assert_eq!(lifted[0], focus(CANVAS, false));
    assert_eq!(lifted[1], focus(EDITOR, true), "before it hears the lift");

    router.focus(Some(CANVAS));
    router.route(&test, touch(1, TouchPhase::Start, 250.0, 250.0));
    router.route(&test, touch(1, TouchPhase::Cancel, 250.0, 250.0));
    assert_eq!(router.focused(), Some(CANVAS), "it was cancelled");

    router.route(&test, touch(1, TouchPhase::Start, 250.0, 250.0));
    router.focus(Some(ROOT));
    router.route(&test, touch(1, TouchPhase::End, 250.0, 250.0));
    assert_eq!(
        router.focused(),
        Some(ROOT),
        "what a long press opened keeps the focus it took"
    );
}

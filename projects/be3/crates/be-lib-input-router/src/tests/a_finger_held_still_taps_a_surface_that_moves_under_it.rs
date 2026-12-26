use super::*;

/// Where `routed` says the finger is on the editor.
fn on_editor(routed: &[Routed<u32>]) -> Vec<Pos2> {
    inputs_for(routed, EDITOR)
        .into_iter()
        .filter_map(|input| match input {
            Input::Touch { pos, .. } => Some(pos),
            _ => None,
        })
        .collect()
}

/// A page still slides in under a finger: the finger went nowhere, so the page hears it where it
/// went down, and a move of its own as far as it moved. Past what a tap allows it is where it is.
#[test]
fn a_finger_held_still_taps_a_surface_that_moves_under_it() {
    let mut test = canvas_with_editor();
    let mut router = Router::new(ROOT);
    let down = router.route(&test, touch(1, TouchPhase::Start, 250.0, 250.0));
    assert_eq!(on_editor(&down), vec![pos2(50.0, 50.0)]);

    test.last().rect = rect(154.0, 200.0, 200.0, 200.0);
    let moved = router.route(&test, touch(1, TouchPhase::Move, 253.0, 250.0));
    assert_eq!(on_editor(&moved), vec![pos2(53.0, 50.0)]);
    let up = router.route(&test, touch(1, TouchPhase::End, 253.0, 250.0));
    assert_eq!(on_editor(&up), vec![pos2(53.0, 50.0)]);

    router.route(&test, touch(2, TouchPhase::Start, 250.0, 250.0));
    test.last().rect = rect(200.0, 200.0, 200.0, 200.0);
    let dragged = router.route(&test, touch(2, TouchPhase::Move, 260.0, 250.0));
    assert_eq!(on_editor(&dragged), vec![pos2(60.0, 50.0)]);
    let back = router.route(&test, touch(2, TouchPhase::Move, 251.0, 250.0));
    assert_eq!(
        on_editor(&back),
        vec![pos2(51.0, 50.0)],
        "a drag stays where the finger is, back where it went down too"
    );
}

use super::*;

#[test]
fn a_finger_landing_beside_a_drag_that_keeps_its_own_goes_nowhere() {
    let mut test = canvas_with_editor();
    test.last().keeps_finger = true;
    let mut router = Router::new(ROOT);

    // One that has yet to move drags nothing: the next takes it into a pinch.
    router.route(&test, touch(1, TouchPhase::Start, 250.0, 250.0));
    let landed = router.route(&test, touch(2, TouchPhase::Start, 150.0, 150.0));
    assert_eq!(targets(&landed), vec![EDITOR, CANVAS, CANVAS]);
    router.route(&test, touch(2, TouchPhase::End, 150.0, 150.0));
    router.route(&test, touch(1, TouchPhase::End, 250.0, 250.0));

    // Whichever of the two lifts first, the drag hears all of its own finger and none of the other.
    for first in [1, 2] {
        router.route(&test, touch(1, TouchPhase::Start, 250.0, 250.0));
        router.route(&test, touch(1, TouchPhase::Move, 300.0, 250.0));
        for phase in [TouchPhase::Start, TouchPhase::Move] {
            assert_eq!(router.route(&test, touch(2, phase, 150.0, 150.0)), vec![]);
        }
        assert_eq!(
            router.route(&test, touch(1, TouchPhase::Move, 310.0, 250.0)),
            vec![Routed::Input {
                target: EDITOR,
                input: touch(1, TouchPhase::Move, 110.0, 50.0),
            }]
        );
        for finger in [first, 3 - first] {
            let at = if finger == 1 { 310.0 } else { 150.0 };
            let lifted = router.route(&test, touch(finger, TouchPhase::End, at, 250.0));
            let heard: &[u32] = if finger == 1 { &[EDITOR] } else { &[] };
            assert_eq!(targets(&lifted), heard, "finger {finger}, {first} first");
        }
    }
    assert!(!router.holding());
}

use super::*;

/// A finger that landed beside a drag rests there as the drag ends: the next one to land presses
/// what it is on, alone, and the resting one is heard of no more.
#[test]
fn a_finger_left_from_beside_a_drag_joins_no_later_gesture() {
    let mut test = canvas_with_editor();
    test.last().keeps_finger = true;
    let mut router = Router::new(ROOT);
    router.route(&test, touch(1, TouchPhase::Start, 250.0, 250.0));
    router.route(&test, touch(1, TouchPhase::Move, 300.0, 250.0));
    router.route(&test, touch(2, TouchPhase::Start, 150.0, 150.0));
    router.route(&test, touch(1, TouchPhase::End, 300.0, 250.0));

    for phase in [TouchPhase::Start, TouchPhase::End] {
        let third = router.route(&test, touch(3, phase, 250.0, 250.0));
        assert_eq!(targets(&third), vec![EDITOR], "{phase:?}");
        assert_eq!(
            router.route(&test, touch(2, TouchPhase::Move, 160.0, 150.0)),
            vec![]
        );
    }
    assert_eq!(
        router.route(&test, touch(2, TouchPhase::End, 160.0, 150.0)),
        vec![]
    );
    assert!(!router.holding());
}

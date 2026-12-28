use super::*;

#[test]
fn a_second_finger_on_a_stacked_docks_title_moves_nothing_while_one_swipes() {
    let mut stack = stack();
    stack.documents();
    let from = stack.title();
    let mut swiped = from;
    let swipe = |stack: &mut Stack, finger: u64, phase: TouchPhase, at: Pos2| {
        stack.harness.finger(finger, phase, at);
        stack.left(11)
    };
    swipe(&mut stack, 1, TouchPhase::Start, from);
    for _ in 0..2 {
        swiped += LEFT / 4.0;
        swipe(&mut stack, 1, TouchPhase::Move, swiped);
    }
    let held = stack.left(11);
    assert!(held.is_some_and(|left| left < 0.0), "{held:?}");

    let other = from + vec2(8.0, 0.0);
    for (phase, at) in [
        (TouchPhase::Start, other),
        (TouchPhase::Move, other + RIGHT / 4.0),
        (TouchPhase::Move, other + RIGHT / 2.0),
        (TouchPhase::End, other + RIGHT / 2.0),
    ] {
        assert_eq!(swipe(&mut stack, 2, phase, at), held, "{phase:?}");
    }
    for _ in 0..2 {
        swiped += LEFT / 4.0;
        swipe(&mut stack, 1, TouchPhase::Move, swiped);
    }
    assert!(stack.left(11) < held, "the first still carries it");
    swipe(&mut stack, 1, TouchPhase::End, swiped);
    stack.harness.settle();
    assert_eq!(stack.left(12), Some(0.0));
}

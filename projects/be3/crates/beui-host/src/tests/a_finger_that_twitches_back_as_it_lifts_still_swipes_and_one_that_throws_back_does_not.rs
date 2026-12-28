use super::*;

#[test]
fn a_finger_that_twitches_back_as_it_lifts_still_swipes_and_one_that_throws_back_does_not() {
    let mut stack = stack();
    stack.documents();
    let swipe = |stack: &mut Stack, by: &[f32]| {
        let from = stack.title();
        stack.harness.touch(TouchPhase::Start, from);
        let by: Vec<Vec2> = by.iter().map(|by| vec2(*by, 0.0)).collect();
        let to = stack.drags(from, &by);
        stack.harness.touch(TouchPhase::End, to);
        stack.harness.settle();
    };
    swipe(&mut stack, &[-30.0, -30.0, -30.0, 25.0, 40.0]);
    assert_eq!(stack.left(11), Some(0.0), "it is thrown back");
    swipe(&mut stack, &[-20.0, -20.0, -20.0, 6.0, 6.0]);
    assert_eq!(stack.left(12), Some(0.0), "a twitch is no throw");
    let slowly_back = [&[50.0; 4][..], &[-2.0; 25][..]].concat();
    swipe(&mut stack, &slowly_back);
    assert_eq!(stack.left(11), Some(0.0), "nor is coming back slowly");
}

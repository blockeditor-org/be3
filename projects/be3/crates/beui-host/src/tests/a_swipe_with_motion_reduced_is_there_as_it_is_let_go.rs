use super::*;

#[test]
fn a_swipe_with_motion_reduced_is_there_as_it_is_let_go() {
    let mut stack = stack();
    stack.documents();
    stack.harness.context().preferences().set_layer(
        PreferenceSource::System,
        PreferenceLayer {
            motion: Some(Motion::Instant),
            ..PreferenceLayer::EMPTY
        },
    );
    stack.harness.settle();
    stack.swipe(LEFT);
    assert_eq!(stack.left(12), Some(0.0));
    assert_eq!(stack.left(11), None);
}

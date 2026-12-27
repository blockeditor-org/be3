use super::*;

const MS: Duration = Duration::from_millis(1);

/// Its picture is of the time it was asked for: an animation late for one frame is due in it.
#[test]
fn an_animation_that_presents_late_is_due_again_at_once() {
    let mut pacing = Pacing::default();
    pacing.request(MS, 1);
    pacing.presented(2 * MS, true, Some(Duration::ZERO), false);
    assert!(pacing.due(2 * MS, 2));
}

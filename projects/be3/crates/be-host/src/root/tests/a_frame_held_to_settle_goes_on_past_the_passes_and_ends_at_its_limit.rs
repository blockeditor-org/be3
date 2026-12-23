use crate::root::{ROOT_PASSES, another_root_pass};
use std::time::{Duration, Instant};

#[test]
fn a_frame_held_to_settle_goes_on_past_the_passes_and_ends_at_its_limit() {
    let now = Instant::now();
    let deadline = now;
    let limit = now + Duration::from_millis(100);
    let again = |served, now, work| {
        another_root_pass(served, 3 * ROOT_PASSES, (now, work), deadline, Some(limit))
    };
    assert!(
        again(true, now, Duration::ZERO),
        "however many passes its threads made of what followed"
    );
    assert!(!again(false, now, Duration::ZERO), "nothing to take in");
    assert!(
        !again(true, limit, Duration::ZERO),
        "an app that answers every answer with another call holds it no longer than its limit"
    );
    assert!(
        !again(
            true,
            limit - Duration::from_millis(4),
            Duration::from_millis(5)
        ),
        "nor does a pass that would end past it"
    );
}

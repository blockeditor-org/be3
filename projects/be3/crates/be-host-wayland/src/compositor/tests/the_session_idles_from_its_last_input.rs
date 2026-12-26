use super::*;

use std::time::Duration;

const LONG: Duration = Duration::from_secs(600);

#[test]
fn the_session_idles_from_its_last_input() {
    let mut harness = Harness::new();
    harness.settle();
    harness.frame(vec![Input::PointerMoved(pos2(5.0, 5.0))]);
    let used = harness.context().clock().now();
    assert_eq!(harness.compositor().idle_since(), Some(used));

    harness.frame_at(used + LONG);
    assert_eq!(
        harness.compositor().idle_since(),
        Some(used),
        "a frame with no input leaves the session as idle as it was"
    );

    harness.frame(vec![Input::PointerMoved(pos2(6.0, 5.0))]);
    let used = harness.context().clock().now();
    assert_eq!(harness.compositor().idle_since(), Some(used));
}

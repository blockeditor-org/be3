use super::*;

use std::time::Duration;

const LONG: Duration = Duration::from_secs(60);

#[test]
fn a_shown_window_that_inhibits_idle_keeps_the_session_awake() {
    let mut harness = Harness::new();
    let (window, _) = harness.open();
    let inhibitor = harness.client.inhibit(&window.surface);
    harness.settle();

    harness.context().clock().advance(LONG);
    harness.frame(Vec::new());
    let awake = harness.context().clock().now();
    assert_eq!(
        harness.compositor().idle_since(),
        Some(awake),
        "a video playing on screen keeps it on"
    );

    harness.compositor().set_locked(true);
    harness.frame(Vec::new());
    let locked = harness.context().clock().now();
    harness.context().clock().advance(LONG);
    harness.frame(Vec::new());
    assert_eq!(
        harness.compositor().idle_since(),
        Some(locked),
        "a window behind the lock screen does not"
    );
    harness.compositor().set_locked(false);
    harness.frame(Vec::new());

    inhibitor.destroy();
    harness.settle();
    let ended = harness.compositor().idle_since();
    harness.context().clock().advance(LONG);
    harness.frame(Vec::new());
    assert_eq!(
        harness.compositor().idle_since(),
        ended,
        "the session idles from when the inhibitor goes away"
    );
}

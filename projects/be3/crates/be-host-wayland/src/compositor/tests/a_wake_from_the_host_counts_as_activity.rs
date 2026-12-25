use super::*;

use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(60);

#[test]
fn a_wake_from_the_host_counts_as_activity() {
    let mut harness = Harness::new();
    let _notification = harness
        .client
        .idle_notification(TIMEOUT.as_millis() as u32, false);
    harness.settle();
    harness.context().clock().advance(TIMEOUT);
    harness.frame(Vec::new());
    assert_eq!(harness.client.received.idle, vec![true]);

    harness.compositor().used();
    harness.frame(Vec::new());
    let woken = harness.context().clock().now();
    assert_eq!(
        harness.compositor().idle_since(),
        Some(woken),
        "the input the host swallowed to wake the screens still wakes the session"
    );
    assert_eq!(harness.client.received.idle, vec![true, false]);
}

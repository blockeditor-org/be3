use super::*;
use crate::state::{NOTICE_READ, PING_TIMEOUT};

#[test]
fn closing_a_window_that_is_not_responding_asks_it_and_closing_it_again_ends_it() {
    let mut harness = Harness::new();
    let (_window, id) = harness.open();
    harness.client.received.ignores_pings = true;
    harness.client.received.pings.clear();

    harness.compositor().windows().close(id);
    harness.settle();
    assert!(
        !harness.client.disconnected(),
        "a client that may still answer is asked to close"
    );
    assert!(
        !harness.client.received.pings.is_empty(),
        "and pinged, in case it is frozen"
    );

    harness.context().clock().advance(PING_TIMEOUT);
    harness.settle();
    assert!(!harness.responding(id));

    harness.compositor().windows().close(id);
    harness.settle();
    assert!(
        !harness.client.disconnected(),
        "one found not responding is asked first, and its notice says what closing it again does"
    );
    harness.compositor().windows().close(id);
    harness.settle();
    assert!(
        !harness.client.disconnected(),
        "a second press at once, as a double click's, comes before anyone read that"
    );
    harness.context().clock().advance(NOTICE_READ);

    harness.compositor().windows().close(id);
    harness.settle();

    assert!(
        harness.client.disconnected(),
        "closing a frozen client again disconnects it"
    );
    assert!(
        harness
            .compositor()
            .windows()
            .list()
            .get_untracked()
            .is_empty(),
        "its window goes"
    );
}

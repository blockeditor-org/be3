use super::*;
use crate::state::PING_TIMEOUT;

#[test]
fn a_program_is_ended_only_while_it_is_not_responding() {
    let mut harness = Harness::new();
    let (_window, id) = harness.open();
    harness.client.received.ignores_pings = true;
    harness.client.received.pings.clear();

    harness.compositor().windows().end_program(id);
    harness.settle();
    assert!(
        !harness.client.disconnected(),
        "one not known to have stopped goes on"
    );
    harness.compositor().windows().close(id);
    harness.settle();
    assert!(
        !harness.client.received.pings.is_empty(),
        "closing its window pings it, in case it is frozen"
    );

    harness.context().clock().advance(PING_TIMEOUT);
    harness.settle();
    assert!(!harness.responding(id));
    for _ in 0..3 {
        harness.compositor().windows().close(id);
        harness.settle();
    }
    assert!(
        !harness.client.disconnected(),
        "closing its window only ever asks it, however often"
    );

    harness.compositor().windows().end_program(id);
    harness.settle();
    assert!(harness.client.disconnected(), "ending it disconnects it");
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

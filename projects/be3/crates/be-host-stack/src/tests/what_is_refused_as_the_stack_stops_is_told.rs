use super::*;

/// The stack is stopped with a change to carry out that it cannot make: the page takes no update of
/// it any more, and the person hears of it all the same.
#[test]
fn what_is_refused_as_the_stack_stops_is_told() {
    let harness = Harness::relayed();
    harness.connect();
    wait_until("connected", |shared| shared.connected);
    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);
    drop(set_access(
        Uuid::new_v4(),
        Uuid::new_v4(),
        be_block_graph::Access::View,
    ));
    stop_now();
    crate::platform::wait_for_stopped();
    assert_eq!(notices_about("Sharing was not changed").len(), 1);
}

use super::*;

/// The stack is stopped with changes it has yet to carry out, which it cannot make: the page takes no
/// update of it any more, and the person hears of them all the same.
#[test]
fn what_is_refused_as_the_stack_stops_is_told() {
    let harness = Harness::relayed();
    harness.connect();
    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);
    for _ in 0..200 {
        crate::refetch(Query::Roots);
        set_parent(Uuid::new_v4(), be_block_graph::BlockParent::Root);
    }
    crate::remove_contact(Uuid::new_v4());
    stop_now();
    crate::platform::wait_for_stopped();
    assert_eq!(notices_about("That contact was not removed").len(), 1);
}

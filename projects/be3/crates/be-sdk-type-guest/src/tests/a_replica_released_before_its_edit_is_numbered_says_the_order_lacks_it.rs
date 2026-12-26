use super::*;

/// A replica asked to close goes once it waited long enough for the server to number its edits:
/// the host is told the order lacks them, so that it keeps them for the next opening.
#[test]
fn a_replica_released_before_its_edit_is_numbered_says_the_order_lacks_it() {
    let mut sim = Sim::<CounterContent>::new(1, counter_module);
    sim.open(0);
    sim.attach(0, 1, true);
    sim.operate(0, 1, Counter::add(1));
    sim.settle();
    assert_eq!(sim.devices[0].status.journaled_taken, 1);

    sim.stalled_submits = true;
    sim.operate(0, 1, Counter::add(5));
    sim.settle();
    sim.close(0);
    sim.advance(crate::replica::CLOSING_PATIENCE);
    sim.settle();
    assert!(sim.devices[0].released, "it waited long enough");
    let status = &sim.devices[0].status;
    assert_eq!(status.taken, 2);
    assert_eq!(status.journaled_taken, 1);
    assert!(!status.journaled && !status.clean);
}

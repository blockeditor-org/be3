use super::*;

/// A peer waits for a head the holder took and it cannot read, with an entry numbered on it behind
/// that: asked to close, it waits no longer than it does for its own edits.
#[test]
fn a_replica_that_waits_for_a_seal_it_cannot_read_closes() {
    let mut sim = Sim::<CounterContent>::new(2, counter_module);
    for device in 0..2 {
        sim.open(device);
        sim.attach(device, 1, true);
    }
    sim.operate(0, 1, Counter::add(1));
    sim.advance(crate::QUIET_INTERVAL);
    let mut elsewhere = sim.head_content();
    elsewhere.apply(&Counter::add(10));
    sim.late_seals = Some(Vec::new());
    sim.not_yet_commit = Some(sim.publish_elsewhere(&elsewhere));
    sim.tell_late_seals();
    sim.operate(0, 1, Counter::add(100));
    sim.settle();

    sim.close(1);
    assert!(sim.devices[1].replica.is_some(), "it waits for the head");
    sim.advance(crate::replica::CLOSING_PATIENCE);
    assert!(sim.devices[1].replica.is_none(), "it closes");
}

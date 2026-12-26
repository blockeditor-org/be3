use super::*;

/// The holder merges a head published elsewhere with what the order held, a follower's edit
/// among it, and every replica is reloaded from that merge: it holds the edit
/// (`Status::sealed_taken`), also while the follower has another one waiting to be numbered. The
/// host holds a rejoin back for as long as the order holds edits that no commit does.
#[test]
fn a_merge_a_replica_is_reloaded_from_counts_as_holding_its_edits() {
    let mut sim = Sim::<CounterContent>::new(2, counter_module);
    sim.open(0);
    sim.open(1);
    sim.attach(1, 1, true);
    sim.operate(1, 1, Counter::add(1));
    sim.settle();
    let mut elsewhere = CounterContent::default();
    elsewhere.apply(&Counter::add(16));
    sim.publish_elsewhere(&elsewhere);
    assert_eq!(count(&sim.head_content()), 17, "it is merged");

    sim.stalled_submits = true;
    sim.operate(1, 1, Counter::add(256));
    sim.settle();
    let status = &sim.devices[1].status;
    assert!(
        status.journaled_taken < status.taken,
        "the order lacks the second"
    );
    assert_eq!(
        status.sealed_taken, status.journaled_taken,
        "the merge holds what the order does"
    );
}

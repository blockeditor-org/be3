use super::*;

/// A seal on the commit a replica is on, counted in another run of the order (the session
/// restarted since), says nothing of how far this run's numbers reach: the replica merges it as
/// a head, rather than taking it as holding what it numbered, which would drop its edit.
#[test]
fn a_seal_counted_in_another_run_of_the_order_is_merged_not_taken_as_news() {
    let mut sim = Sim::<CounterContent>::new(1, counter_module);
    sim.open(0);
    sim.attach(0, 1, true);
    sim.operate(0, 1, Counter::add(1));
    sim.settle();
    for _ in 0..3 {
        sim.advance(crate::QUIET_INTERVAL);
        sim.settle();
    }
    assert_eq!(count(&sim.head_content()), 1);
    let on = sim.head.expect("sealed");

    // On its way to the server, which starts a run over only while nothing it numbered is unsealed.
    sim.stalled_submits = true;
    sim.operate(0, 1, Counter::add(5));
    sim.settle();

    // Another run of the order on the same commit sealed this, through the number the edit gets.
    sim.quiet = true;
    let mut other = sim.head_content();
    other.apply(&Counter::add(100));
    let elsewhere = sim.publish_elsewhere(&other);
    let through = sim.order.sequence + 1;
    let stored = sim.commits.get_mut(&elsewhere).expect("stored");
    assert_eq!(stored.parents, [on]);
    stored.sealed_through = Some((through, Run { number: 1, ..FIRST }));
    sim.quiet = false;
    sim.moved(elsewhere, None);
    sim.settle();
    sim.unstall();
    sim.settle();
    for _ in 0..3 {
        sim.advance(crate::QUIET_INTERVAL);
        sim.settle();
    }
    assert_eq!(count(&sim.content(0)), 106, "the edit was kept");
    assert_eq!(count(&sim.head_content()), 106);
    assert!(sim.errors.is_empty(), "{:?}", sim.errors);
}

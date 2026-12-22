use super::*;

/// The connection drops and this device numbers an edit of its own, and the host, yet to note that
/// the session ended, answers that the head is a seal of the server's order through that number:
/// the seal does not hold that edit, and holds one this replica never heard.
#[test]
fn a_seal_answered_before_the_host_noted_the_session_ended_takes_none_of_this_devices_edits() {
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

    sim.operate(0, 1, Counter::add(5));
    sim.settle();
    let numbered = sim
        .journal
        .as_ref()
        .and_then(|journal| journal.entries.last())
        .expect("the server numbered the edit")
        .sequence;

    // Another device sealed the edit and one more the server numbered after it.
    let mut other = sim.head_content();
    other.apply(&Counter::add(5));
    other.apply(&Counter::add(100));
    sim.quiet = true;
    let elsewhere = sim.publish_elsewhere(&other);
    sim.quiet = false;
    sim.commits
        .get_mut(&elsewhere)
        .expect("stored")
        .sealed_through = Some((numbered + 1, FIRST));

    sim.offline_submits = true;
    sim.operate(0, 1, Counter::add(20));
    sim.settle();
    let resumed = sim.resumed[0];
    sim.end_unnoted = true;
    sim.moved(elsewhere, None);
    sim.settle();
    assert!(sim.resumed[0] > resumed + 1, "it asked again");
    for _ in 0..3 {
        sim.advance(crate::QUIET_INTERVAL);
        sim.settle();
    }
    assert_eq!(count(&sim.content(0)), 126, "every edit counts once");
    assert_eq!(count(&sim.head_content()), 126);
    assert!(sim.errors.is_empty(), "{:?}", sim.errors);
}

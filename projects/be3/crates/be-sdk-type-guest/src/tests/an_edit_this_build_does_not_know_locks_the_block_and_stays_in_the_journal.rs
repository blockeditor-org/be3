use super::*;

/// An edit a newer build made, which this one cannot decode, stays in the journal for a build
/// that can: the replicas that cannot apply it neither edit nor seal the content without it,
/// after opening again too.
#[test]
fn an_edit_this_build_does_not_know_locks_the_block_and_stays_in_the_journal() {
    let mut sim = Sim::<ChecklistContent>::new(2, checklist_module);
    sim.open(0);
    sim.open(1);
    sim.attach(0, 1, true);
    sim.operate(0, 1, add("kept"));
    sim.settle();
    sim.advance(crate::QUIET_INTERVAL);
    let unknown = Submitted {
        first: 1,
        through: 1,
        unanswered: false,
        entry: Entry::Operation(be_block_session::Payload::Inline(vec![0xff; 4])),
    }
    .encode();
    sim.submit_as(1, unknown.clone());
    let journaled = |sim: &Sim<ChecklistContent>| {
        let journal = sim.journal.as_ref().expect("a journal");
        journal
            .entries
            .iter()
            .any(|entry| entry.sequence > journal.base.sequence && entry.payload == unknown)
    };

    for round in 0..2 {
        for device in 0..2 {
            assert!(sim.devices[device].status.incompatible, "device {device}");
            assert!(sim.devices[device].status.diverged, "device {device}");
        }
        sim.operate(0, 1, add("refused"));
        sim.settle();
        sim.advance(crate::QUIET_INTERVAL);
        assert_eq!(texts(&sim.head_content()), ["kept"], "round {round}");
        assert!(journaled(&sim), "round {round}");
        sim.reopen(0);
        sim.settle();
    }
}

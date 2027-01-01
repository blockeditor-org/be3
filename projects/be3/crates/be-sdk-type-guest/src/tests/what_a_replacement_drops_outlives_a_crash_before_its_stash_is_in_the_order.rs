use super::*;

/// The holder crashes with what a replacement dropped in a stash the order does not name yet, or in
/// none as the disk takes none. It sealed nothing over it, nor merged another head in, so the
/// replica opened next finds it in the journal and keeps it.
#[test]
fn what_a_replacement_drops_outlives_a_crash_before_its_stash_is_in_the_order() {
    for (stashes, moves) in [(true, false), (true, true), (false, false), (false, true)] {
        let mut sim = Sim::<CounterContent>::new(2, counter_module);
        sim.open(0);
        sim.attach(0, 1, true);
        sim.open(1);
        sim.attach(1, 1, true);
        sim.operate(0, 1, Counter::add(1));
        sim.settle();
        sim.stalled_submits = true;
        let mut replacement = CounterContent::default();
        replacement.apply(&Counter::add(100));
        sim.replace(0, &replacement);
        sim.settle();
        let (_, call) = sim.held.remove(0);
        sim.stalled_submits = false;
        sim.operate(1, 1, Counter::add(10));
        sim.settle();
        sim.crash(1);
        let Call::Submit { submission, .. } = call else {
            panic!("the replacement is on its way");
        };
        (sim.stalled_submits, sim.stash_stalled) = (stashes, !stashes);
        sim.number(0, submission);
        sim.settle();
        assert_eq!(sim.held.len(), 1, "the stash is on its way");
        if !stashes {
            let Some((0, Call::Stash { reply, .. })) = sim.held.pop() else {
                panic!("what was typed is on its way to history");
            };
            sim.to(0, |host| reply.send(host, &Err("the disk is full".into())));
            sim.settle();
        }
        if moves {
            sim.publish_elsewhere(&CounterContent::default());
        }
        sim.advance(crate::QUIET_INTERVAL);
        sim.crash(0);
        sim.held.clear();
        sim.unstall();

        sim.open(0);
        sim.settle();
        assert!(
            sim.kept(|content| count(content) == 11),
            "stashed: {stashes}, another head: {moves}"
        );
    }
}

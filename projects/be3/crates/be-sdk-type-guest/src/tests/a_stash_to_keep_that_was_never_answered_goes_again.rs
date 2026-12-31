use super::*;

/// The connection goes with the stash of what a replacement dropped on its way to the order, and
/// nothing says whether it got there. It goes again, so the holder seals again, whether the order
/// had the first or not.
#[test]
fn a_stash_to_keep_that_was_never_answered_goes_again() {
    for numbered in [false, true] {
        let mut sim = Sim::<CounterContent>::new(2, counter_module);
        sim.open(0);
        sim.attach(0, 1, true);
        sim.open(1);
        sim.attach(1, 1, true);
        sim.stalled_submits = true;
        let mut replacement = CounterContent::default();
        replacement.apply(&Counter::add(100));
        sim.replace(0, &replacement);
        sim.settle();
        let (_, Call::Submit { submission, .. }) = sim.held.remove(0) else {
            panic!("the replacement is on its way");
        };
        sim.stalled_submits = false;
        sim.operate(1, 1, Counter::add(10));
        sim.settle();
        sim.crash(1);
        sim.stalled_submits = true;
        sim.number(0, submission);
        sim.settle();
        let Some((
            0,
            Call::Submit {
                reply, submission, ..
            },
        )) = sim.held.pop()
        else {
            panic!("the stash is on its way to the order");
        };
        sim.stalled_submits = false;
        let lost = be_sdk_type_api::host::Submitted::Unanswered("the connection dropped".into());
        sim.to(0, |host| reply.send(host, &lost));
        if numbered {
            sim.number(0, submission);
        }
        sim.operate(0, 1, Counter::add(1));
        for _ in 0..2 {
            sim.advance(crate::QUIET_INTERVAL);
        }
        assert_eq!(count(&sim.head_content()), 101);
        assert!(sim.kept(|content| count(content) == 10));
        assert!(sim.devices[0].status.clean, "nothing waits for good");
    }
}

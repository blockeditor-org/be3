use super::*;

/// What someone else types as a replacement is on its way is numbered before it, and whoever asked for it
/// is gone before it lands. Whoever holds the lease then keeps what was typed: the peer that
/// typed it, or the replica opened next.
#[test]
fn what_a_replacement_drops_is_kept_though_whoever_asked_for_it_is_gone() {
    for stays in [false, true] {
        let mut sim = Sim::<CounterContent>::new(2, counter_module);
        for device in 0..2 {
            sim.open(device);
            sim.attach(device, 1, true);
        }
        sim.operate(0, 1, Counter::add(1));
        sim.settle();
        sim.stalled_submits = true;
        let mut replacement = CounterContent::default();
        replacement.apply(&Counter::add(100));
        sim.replace(0, &replacement);
        sim.settle();
        sim.stalled_submits = false;
        let (_, call) = sim.held.remove(0);
        sim.operate(1, 1, Counter::add(10));
        sim.settle();
        let Call::Submit { submission, .. } = call else {
            panic!("the replacement is on its way");
        };
        sim.crash(0);
        if !stays {
            sim.crash(1);
        }
        sim.number(0, submission);
        sim.settle();
        if !stays {
            sim.open(0);
            sim.settle();
        }
        assert_eq!(count(&sim.content(usize::from(stays))), 100);
        assert!(sim.kept(|content| count(content) == 11));
    }
}

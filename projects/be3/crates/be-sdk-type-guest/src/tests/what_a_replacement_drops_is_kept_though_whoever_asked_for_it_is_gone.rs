use super::*;

/// What is typed after a replacement was asked for is numbered before it, and whoever asked for it
/// is gone before it lands. Whoever holds the lease then keeps what was typed: a peer that was
/// there, or the replica opened next.
#[test]
fn what_a_replacement_drops_is_kept_though_whoever_asked_for_it_is_gone() {
    for peers in [0, 1] {
        let mut sim = Sim::<CounterContent>::new(1 + peers, counter_module);
        for device in 0..=peers {
            sim.open(device);
            sim.attach(device, 1, true);
        }
        sim.operate(0, 1, Counter::add(1));
        sim.settle();
        sim.stalled_submits = true;
        let mut replacement = CounterContent::default();
        replacement.apply(&Counter::add(100));
        sim.send_from_editor(0, 1, FromEditor::Replace(replacement.encode()));
        sim.settle();
        sim.stalled_submits = false;
        let (_, call) = sim.held.remove(0);
        sim.operate(0, 1, Counter::add(10));
        sim.settle();
        let Call::Submit { submission, .. } = call else {
            panic!("the replacement is on its way");
        };
        sim.crash(0);
        sim.number(0, submission);
        sim.settle();
        if peers == 0 {
            sim.open(0);
            sim.settle();
        }
        assert_eq!(count(&sim.content(peers)), 100);
        assert!(sim.kept(|content| count(content) == 11));
    }
}

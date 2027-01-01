use super::*;

/// The host answers at once that it does not know what became of the stash of what a replacement
/// dropped, as once the block's edits were discarded. It goes again after a while, and nothing seals
/// before it: the journal alone holds what was dropped.
#[test]
fn a_stash_to_keep_nobody_answers_for_goes_again_on_a_timer() {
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
    let Some((_, Call::Submit { submission, .. })) = sim.held.pop() else {
        panic!("the replacement is on its way");
    };
    sim.stalled_submits = false;
    sim.operate(1, 1, Counter::add(10));
    sim.settle();
    sim.crash(1);
    sim.stalled_submits = true;
    sim.number(0, submission);
    sim.settle();
    for _ in 0..2 {
        let Some((0, Call::Submit { reply, .. })) = sim.held.pop() else {
            panic!("the stash is on its way to the order");
        };
        let lost = be_sdk_type_api::host::Submitted::Unanswered("edits were discarded".into());
        sim.to(0, |host| reply.send(host, &lost));
        sim.settle();
        assert!(sim.held.is_empty(), "it waits before it goes again");
        sim.advance(crate::QUIET_INTERVAL);
        assert_eq!(sim.held.len(), 1, "it goes again");
        assert_eq!(sim.head, None, "nothing seals before it");
    }
}

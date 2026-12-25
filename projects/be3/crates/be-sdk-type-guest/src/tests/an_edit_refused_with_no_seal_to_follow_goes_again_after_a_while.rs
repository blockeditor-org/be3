use super::*;

/// The server refuses the one edit of a replica alone in its session for its own reasons (its
/// store failed, say). Nothing is numbered, so no seal follows: the edit goes again on its timer
/// until the server takes it, and what is typed after it follows.
#[test]
fn an_edit_refused_with_no_seal_to_follow_goes_again_after_a_while() {
    let mut sim = Sim::<CounterContent>::new(1, counter_module);
    sim.open(0);
    sim.attach(0, 1, true);
    let room = std::mem::replace(&mut sim.largest_submission, 0);
    sim.operate(0, 1, Counter::add(1));
    sim.operate(0, 1, Counter::add(2));
    sim.settle();
    sim.advance(5_000);
    assert_eq!(sim.numbered, 0, "refused twice");
    sim.largest_submission = room;
    sim.advance(5_000);
    assert_eq!(sim.numbered, 0, "each wait is twice the one before");
    sim.advance(5_000);
    assert_eq!(sim.numbered, 2);
    sim.advance(crate::QUIET_INTERVAL);
    assert_eq!(count(&sim.head_content()), 3);
}

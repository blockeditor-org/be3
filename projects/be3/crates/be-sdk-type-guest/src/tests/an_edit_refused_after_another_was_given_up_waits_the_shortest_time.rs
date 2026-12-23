use super::*;

/// An edit is refused for now, twice, and then for good, so its replica gives it up. The next
/// edit refused waits as long as a first refusal does: the long wait went with the edit it was for.
#[test]
fn an_edit_refused_after_another_was_given_up_waits_the_shortest_time() {
    let mut sim = Sim::<CounterContent>::new(1, counter_module);
    sim.open(0);
    sim.attach(0, 1, true);
    let room = std::mem::replace(&mut sim.largest_submission, 0);
    sim.operate(0, 1, Counter::add(1));
    sim.settle();
    sim.advance(5_000);
    sim.devices[0].may_edit = false;
    sim.advance(10_000);
    assert_eq!(count(&sim.content(0)), 0, "given up");
    sim.devices[0].may_edit = true;
    sim.operate(0, 1, Counter::add(2));
    sim.settle();
    sim.largest_submission = room;
    assert_eq!(sim.numbered, 0, "refused for now");
    sim.advance(5_000);
    assert_eq!(sim.numbered, 1);
    assert_eq!(count(&sim.content(0)), 2);
}

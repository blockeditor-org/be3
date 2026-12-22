use super::*;

/// The server will never take a seal it refused for what it holds, so the holder makes no other
/// until the order holds more, and says so once however many are refused. An edit that makes the
/// content one the server takes saves everything.
#[test]
fn a_seal_the_server_refuses_for_good_waits_for_the_next_edit_and_is_told_once() {
    let mut sim = Sim::<CounterContent>::new(1, counter_module);
    sim.open(0);
    sim.attach(0, 1, true);
    sim.operate(0, 1, Counter::add(2));
    sim.settle();
    sim.refuse_publishes = true;
    sim.advance(crate::QUIET_INTERVAL);
    assert_eq!(sim.failed_publishes, 1, "the due seal was made and refused");
    assert_eq!(sim.errors.len(), 1, "{:?}", sim.errors);
    for _ in 0..600 {
        sim.advance(1_000);
    }
    assert_eq!(sim.failed_publishes, 1, "the same seal was made again");
    assert!(!sim.devices[0].status.owes_seal);

    sim.operate(0, 1, Counter::add(1));
    sim.settle();
    sim.advance(2 * crate::QUIET_INTERVAL);
    assert_eq!(sim.failed_publishes, 2, "the new edit is sealed");
    assert_eq!(sim.errors.len(), 1, "told twice: {:?}", sim.errors);
    assert_eq!(count(&sim.content(0)), 3, "the editor keeps its edits");

    sim.refuse_publishes = false;
    sim.operate(0, 1, Counter::add(4));
    sim.settle();
    sim.advance(2 * crate::QUIET_INTERVAL);
    assert_eq!(count(&sim.head_content()), 7);
    assert!(!sim.devices[0].status.owes_seal);
}

use super::*;

/// Another device replaces the content while an edit here is on its way: only this replica has it
/// then. The host is told it is held nowhere, and nor is what is typed next, until the order names
/// the stash that holds it.
#[test]
fn edits_a_replacement_drops_unsent_stay_with_the_host_until_their_stash_is_in_the_order() {
    let mut sim = Sim::<CounterContent>::new(2, counter_module);
    for device in 0..2 {
        sim.open(device);
        sim.attach(device, 1, true);
    }
    sim.stalled_submits = true;
    sim.operate(1, 1, Counter::add(1));
    sim.settle();
    let mut replacement = CounterContent::default();
    replacement.apply(&Counter::add(100));
    sim.send_from_editor(0, 1, FromEditor::Replace(replacement.encode()));
    sim.settle();
    let (device, reload) = sim.held.pop().expect("the replacement is on its way");
    let edit = std::mem::take(&mut sim.held);
    (sim.stalled_submits, sim.stash_stalled) = (false, true);
    sim.act(device, reload);
    sim.settle();
    let Some((1, Call::Stash { reply, .. })) = sim.held.pop() else {
        panic!("the edit is on its way to history");
    };
    sim.to(1, |host| reply.send(host, &Err("the disk is full".into())));
    sim.settle();
    assert_eq!(sim.devices[1].status.journaled_taken, 0);
    sim.operate(1, 1, Counter::add(10));
    sim.settle();
    assert_eq!(sim.devices[1].status.journaled_taken, 0);
    assert!(sim.journal_operations().is_empty(), "what is typed waits");

    drop(edit);
    sim.unstall();
    sim.advance(60_000);
    assert_eq!(sim.devices[1].status.journaled_taken, 2);
    sim.advance(crate::QUIET_INTERVAL);
    assert_eq!(count(&sim.head_content()), 110);
    assert!(sim.kept(|content| count(content) == 1));
}

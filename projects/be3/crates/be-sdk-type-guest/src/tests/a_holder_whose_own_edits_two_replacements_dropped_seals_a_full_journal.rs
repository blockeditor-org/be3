use super::*;

/// Two replacements from elsewhere each drop an edit of the holder's, and the journal is full: the
/// stash of the first is taken only after a seal, and the second's waits for that one. The holder
/// seals, or neither would ever go.
#[test]
fn a_holder_whose_own_edits_two_replacements_dropped_seals_a_full_journal() {
    let mut sim = Sim::<CounterContent>::new(2, counter_module);
    for device in 0..2 {
        sim.open(device);
        sim.attach(device, 1, true);
    }
    sim.stalled_from = Some(0);
    for (edit, replacement) in [(1, 100), (10, 200)] {
        sim.operate(0, 1, Counter::add(edit));
        sim.settle();
        let mut content = CounterContent::default();
        content.apply(&Counter::add(replacement));
        sim.replace(1, &content);
        sim.settle();
    }
    let sealed = sim.head;
    let Some((0, Call::Submit { reply, .. })) = sim.held.pop() else {
        panic!("the first stash is on its way to the order");
    };
    let full = be_sdk_type_api::host::Submitted::NotTaken("the journal is full".into());
    sim.to(0, |host| reply.send(host, &full));
    sim.settle();
    sim.advance(crate::QUIET_INTERVAL);
    assert_ne!(sim.head, sealed, "a seal empties the journal");

    sim.held.clear();
    sim.stalled_from = None;
    for _ in 0..4 {
        sim.advance(crate::QUIET_INTERVAL);
    }
    assert_eq!(count(&sim.head_content()), 200);
    assert!(sim.kept(|content| count(content) == 1));
    assert!(sim.kept(|content| count(content) == 110));
    assert!(sim.devices[0].status.clean);
}

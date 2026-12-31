use super::*;

/// Two replacements from elsewhere each drop an edit the order never had, and the stash of the
/// first is refused once. The second's waits for it: numbered before, it would count the first edit
/// as held too, and a crash would lose that.
#[test]
fn edits_two_replacements_drop_unsent_are_in_the_order_one_stash_after_another() {
    let mut sim = Sim::<CounterContent>::new(2, counter_module);
    for device in 0..2 {
        sim.open(device);
        sim.attach(device, 1, true);
    }
    sim.stalled_from = Some(1);
    for (edit, replacement) in [(1, 100), (10, 200)] {
        sim.operate(1, 1, Counter::add(edit));
        sim.settle();
        let mut content = CounterContent::default();
        content.apply(&Counter::add(replacement));
        sim.send_from_editor(0, 1, FromEditor::Replace(content.encode()));
        sim.settle();
    }
    let keeps = |sim: &mut Sim<CounterContent>| {
        let mut held = std::mem::take(&mut sim.held);
        held.retain(|(_, call)| {
            let Call::Submit { submission, .. } = call else {
                return false;
            };
            let entry = Submitted::decode(&submission.payload).unwrap().entry;
            matches!(entry, Entry::Keep { .. })
        });
        held
    };
    // Sealed over since it went, it goes again at once.
    let mut first = keeps(&mut sim);
    assert_eq!(first.len(), 1, "one stash is on its way to the order");
    let Some((1, Call::Submit { reply, .. })) = first.pop() else {
        panic!("it is the peer's");
    };
    let full = be_sdk_type_api::host::Submitted::NotTaken("the journal is full".into());
    sim.to(1, |host| reply.send(host, &full));
    sim.settle();
    assert_eq!(sim.devices[1].status.journaled_taken, 0);
    let [(1, Call::Submit { submission, .. })] = &keeps(&mut sim)[..] else {
        panic!("the first goes again, and the second waits");
    };
    assert_eq!(Submitted::decode(&submission.payload).unwrap().through, 1);
    sim.number(1, submission.clone());
    sim.settle();
    assert_eq!(sim.devices[1].status.journaled_taken, 1);
    sim.unstall();
    assert_eq!(sim.devices[1].status.journaled_taken, 2);
    assert_eq!(count(&sim.head_content()), 200);
    assert!(sim.kept(|content| count(content) == 1));
    assert!(sim.kept(|content| count(content) == 110));
}

use super::*;

/// The stash of what a replacement dropped at a peer is refused by a full journal, and what the peer
/// types next waits behind it. Once a seal trims the journal both go: the edit lands, and history
/// keeps the stash.
#[test]
fn an_edit_made_after_a_stash_a_full_journal_refused_lands_after_it() {
    let mut sim = Sim::<ChecklistContent>::new(2, checklist_module);
    for device in 0..2 {
        sim.open(device);
        sim.attach(device, 1, true);
    }
    sim.operate(0, 1, add("sealed"));
    sim.advance(crate::QUIET_INTERVAL);
    // On its way as the holder replaces the content: dropped, and stashed.
    sim.stalled_from = Some(1);
    sim.operate(1, 1, add("dropped"));
    sim.settle();
    let dropped = std::mem::take(&mut sim.held);
    let mut replacement = ChecklistContent::default();
    replacement.apply(&add("replacement"));
    sim.send_from_editor(0, 1, FromEditor::Replace(replacement.encode()));
    sim.settle();
    sim.operate(1, 1, add("after"));
    sim.settle();
    sim.advance(crate::QUIET_INTERVAL);
    sim.stalled_from = None;
    assert_eq!(sim.held.len(), 1, "the stash");
    let Some((1, Call::Submit { reply, .. })) = sim.held.pop() else {
        panic!("only submissions wait");
    };
    // As it went after every seal so far, it waits for the next.
    let full = be_sdk_type_api::host::Submitted::NotTaken("the journal is full".into());
    sim.to(1, |host| reply.send(host, &full));
    sim.settle();
    sim.operate(0, 1, add("sealed next"));
    for _ in 0..3 {
        sim.advance(crate::QUIET_INTERVAL);
    }
    let mut held = texts(&sim.head_content());
    held.sort();
    assert_eq!(held, ["after", "replacement", "sealed next"]);
    assert!(sim.kept(|content| texts(content).contains(&"dropped".to_owned())));
    drop(dropped);
}

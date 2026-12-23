use super::*;

/// A peer's edit and the stash of what a replacement dropped there are both refused by a full
/// journal. Once a seal trims it both go again, whichever was refused last: the edit lands, and
/// history keeps the stash.
#[test]
fn an_edit_a_full_journal_refused_lands_though_a_stash_was_refused_after_it() {
    for stash_last in [false, true] {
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
        sim.operate(1, 1, add("refused"));
        sim.settle();
        sim.advance(crate::QUIET_INTERVAL);
        sim.stalled_from = None;
        let mut refused = std::mem::take(&mut sim.held);
        assert_eq!(refused.len(), 2, "the stash and the edit");
        if !stash_last {
            refused.reverse();
        }
        // As the submissions went after every seal so far, they wait for the next.
        for (device, call) in refused {
            let Call::Submit { reply, .. } = call else {
                panic!("only submissions wait");
            };
            let full = be_sdk_type_api::host::Submitted::NotTaken("the journal is full".into());
            sim.to(device, |host| reply.send(host, &full));
        }
        sim.settle();
        sim.operate(0, 1, add("sealed next"));
        for _ in 0..3 {
            sim.advance(crate::QUIET_INTERVAL);
        }
        let mut held = texts(&sim.head_content());
        held.sort();
        assert_eq!(held, ["refused", "replacement", "sealed next"]);
        assert!(sim.kept(|content| texts(content).contains(&"dropped".to_owned())));
        drop(dropped);
    }
}

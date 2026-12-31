use super::*;

/// The holder keeps what a replacement dropped of another's. Its stash and an edit of its own are
/// both refused by a full journal. Once a seal trims it both go again, whichever was refused last:
/// the edit lands, and history keeps the stash.
#[test]
fn an_edit_a_full_journal_refused_lands_though_a_stash_was_refused_after_it() {
    for stash_last in [false, true] {
        let mut sim = Sim::<ChecklistContent>::new(3, checklist_module);
        for device in 0..3 {
            sim.open(device);
            sim.attach(device, 1, true);
        }
        sim.operate(0, 1, add("sealed"));
        sim.advance(crate::QUIET_INTERVAL);
        // Numbered before the replacement, which was made without it.
        sim.stalled_from = Some(1);
        let mut replacement = ChecklistContent::default();
        replacement.apply(&add("replacement"));
        sim.replace(1, &replacement);
        sim.settle();
        sim.operate(2, 1, add("dropped"));
        sim.settle();
        sim.stalled_from = Some(0);
        let (_, call) = sim.held.pop().expect("the replacement is on its way");
        sim.act(1, call);
        sim.settle();
        sim.operate(0, 1, add("refused"));
        sim.settle();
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
        for _ in 0..3 {
            sim.advance(crate::QUIET_INTERVAL);
        }
        let mut held = texts(&sim.head_content());
        held.sort();
        assert_eq!(held, ["refused", "replacement"]);
        assert!(sim.kept(|content| texts(content).contains(&"dropped".to_owned())));
    }
}

use super::*;

/// A block just made is edited on a session its device made up until the join is answered, which
/// opens its replica again: on a head that holds some of the edits, with the others given again,
/// an undo among them. Every step is still there, each once, and what was undone stays so.
#[test]
fn a_replica_opened_again_as_it_joins_keeps_its_undo_steps() {
    for given_again in 0..=6 {
        let mut sim = Sim::<ChecklistContent>::new(1, checklist_module);
        sim.open(0);
        sim.attach(0, 1, true);
        // What is given again is what no order is known to hold.
        sim.stalled_submits = true;
        // Each local edit, none for the undo, and the content it left.
        let mut kept = Vec::new();
        let mut heads = vec![sim.mirror(0, 1).clone()];
        let edit = |sim: &mut Sim<ChecklistContent>, text: &str| {
            let message = sim
                .editors
                .get_mut(&(0, 1))
                .and_then(|mirror| mirror.operate(None, add(text)))
                .expect("an editor operates once it has content");
            sim.send_from_editor(0, 1, message.clone());
            sim.settle();
            sim.advance(1_000);
            message
        };
        for text in ["one", "two", "three", "undone"] {
            kept.push(Some(edit(&mut sim, text)));
            heads.push(sim.mirror(0, 1).clone());
        }
        assert!(sim.change(0, Change::Undo));
        kept.push(None);
        heads.push(sim.mirror(0, 1).clone());
        kept.push(Some(edit(&mut sim, "four")));
        heads.push(sim.mirror(0, 1).clone());
        assert_eq!(texts(&sim.content(0)), ["one", "two", "three", "four"]);

        let held = kept.len() - given_again;
        let head = (held > 0).then(|| sim.write(heads[held].encode(), Vec::new()));
        let mut numbering = be_block_session::Numbering::default();
        numbering.give_up(held as u64);
        // The seal of them starts the journal.
        let journal = head.map(|head| Journal {
            tag: Hash::from_bytes(TAG.0),
            run: FIRST,
            base: JournalBase {
                commit: Some(head),
                sequence: held as u64,
                state: crate::wire::BaseState {
                    content: heads[held].session_state(),
                    origins: vec![(sim.devices[0].origin, held as u64, (0, held as u64))],
                    ..Default::default()
                }
                .encode(),
                parts: Vec::new(),
            },
            lost: false,
            entries: Vec::new(),
        });
        let opening = Opening {
            journal,
            content_type: ChecklistContent::CONTENT_TYPE,
            numbering,
            ..opening(sim.devices[0].client, head, sim.lease.clone())
        };
        sim.with_replica(0, |replica, host| replica.reopen(host, opening));
        sim.with_replica(0, |replica, host| replica.attach(host, 1, true, 0));
        for again in kept.split_off(held) {
            match again {
                Some(message) => sim.send_from_editor(0, 1, message),
                None => {
                    let _ = sim.with_replica(0, |replica, host| replica.change(host, Change::Undo));
                }
            }
        }
        sim.with_replica(0, |replica, host| replica.resent(host, 1));
        sim.with_replica(0, |replica, host| replica.all_resent(host));
        sim.settle();
        assert_eq!(
            texts(&sim.content(0)),
            ["one", "two", "three", "four"],
            "{given_again} given again"
        );
        let mut seen = Vec::new();
        while sim.change(0, Change::Undo) {
            seen.push(texts(&sim.content(0)).join(" "));
        }
        assert_eq!(
            seen,
            ["one two three", "one two", "one", ""],
            "{given_again} given again"
        );
    }
}

use super::*;

/// A reader outside the session (`replay`) counts an edit once that the order numbered twice, and
/// none its base holds already, as a merge's does of the edits a device kept unanswered.
#[test]
fn a_reader_outside_the_session_passes_over_a_copy_of_an_edit_the_order_holds() {
    let mut sim = Sim::<ProseContent>::new(1, prose_module);
    sim.open(0);
    sim.attach(0, 1, true);
    sim.type_at(0, 1, 0, "start\n");
    sim.settle();
    sim.advance(crate::QUIET_INTERVAL);
    sim.type_at(0, 1, 0, "once ");
    sim.settle();
    let journal = sim.journal.clone().expect("a journal");
    let entry = journal
        .entries
        .last()
        .expect("the edit is numbered")
        .clone();
    let head = sim.commits[&sim.head.expect("a head")].bytes.clone();
    let read = |journal: be_sdk_type_api::Journal| {
        let unread = be_block_content::PartReader::new(|_, _, _| {
            Box::pin(std::future::ready(Err("no part is read".to_owned())))
        });
        let head = be_sdk_type_api::Loaded {
            bytes: head.clone(),
            parts: Vec::new(),
        };
        let replay = crate::replica::replay::<ProseContent>(Some(head), outside(journal), unread);
        let replayed = pollster::block_on(replay).expect("the journal replays");
        prose(&ProseContent::decode(&replayed.bytes).unwrap())
    };

    let mut twice = journal.clone();
    twice.entries.push(be_sdk_type_api::JournalEntry {
        sequence: entry.sequence + 1,
        counter: entry.counter + 100,
        ..entry.clone()
    });
    assert_eq!(read(twice), "once start\n");

    let mut held = journal;
    let sent = crate::wire::Submitted::decode(&entry.payload).expect("the entry decodes");
    let mut state = crate::wire::BaseState::decode(&held.base.state).expect("the base decodes");
    let at = held.base.sequence;
    state.origins.retain(|(origin, ..)| *origin != entry.origin);
    state
        .origins
        .push((entry.origin, sent.through, (held.run.number, at)));
    held.base.state = state.encode();
    assert_eq!(read(held), "start\n");
}

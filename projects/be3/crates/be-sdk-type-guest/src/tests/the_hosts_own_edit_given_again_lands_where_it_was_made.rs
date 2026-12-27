use super::*;

/// The host edits a block on the commit it has while its join is out: it makes the edit on what it
/// reads of the block, with no positions of its replica's. The join answers a journal in which
/// another device typed since. Given again, the edit lands where the host made it.
#[test]
fn the_hosts_own_edit_given_again_lands_where_it_was_made() {
    let mut sim = Sim::<ProseContent>::new(2, prose_with_undo_module);
    sim.keeps_edits = true;
    sim.publish_elsewhere(&prose_of("one two three four"));
    sim.open(0);
    sim.attach(0, 1, true);
    sim.type_at(0, 1, 0, "from ");
    sim.settle();

    let journal = sim.journal.take();
    sim.stalled_from = Some(1);
    sim.open(1);
    let host = be_sdk_type_api::HOST_EDITOR;
    sim.with_replica(1, |replica, on| replica.attach(on, host, true, 0));
    let read = ProseContent::decode(&sim.content(1).encode()).expect("it is readable");
    let typed = read
        .text(ObjectId::ROOT, Prose::BODY)
        .and_then(|body| body.insert(9, 7, b" and".to_vec()))
        .expect("there is somewhere to type");
    let operation = FromEditor::Operate {
        gesture: None,
        operation: ProseContent::encode_operation(&Prose::BODY.edit(ObjectId::ROOT, typed).into()),
    };
    sim.send_from_editor(1, host, operation);
    sim.settle();
    assert_eq!(prose(&sim.content(1)), "one two and three four");

    sim.held.clear();
    sim.stalled_from = None;
    sim.journal = journal;
    sim.reopen(1);
    for device in 0..2 {
        assert_eq!(prose(&sim.content(device)), "from one two and three four");
    }
}

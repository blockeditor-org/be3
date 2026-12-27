use super::*;

/// Two notes that went to a presentation in one move, one of which then left it: neither is taken
/// back, the person told why, so what still lists a note is where it is.
#[test]
fn a_move_one_of_whose_blocks_went_on_is_not_taken_back() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let [from, to, on] = ["From", "To", "On"].map(presentation);
    let (mut transfers, mut host) = (Transfers::default(), Typed::default());
    let notes = [(); 2].map(|()| note_in(to, &mut transfers, &mut host));
    let moved = BlockMove {
        id: Uuid::new_v4(),
        blocks: notes
            .map(|block| MovedBlock {
                block,
                parent: Some(DeletedFrom::Block(from)),
            })
            .to_vec(),
        from: Some(from),
        to: Some(to),
    };
    let source = SidebarDragSource::Block(to);
    transfers.queue_move(&mut host, Change::own(), notes[1], NOTE, source, on, false);
    step_until(&mut transfers, &mut host, "moved it on", str::is_empty);

    step_whole(&moved, true, &mut transfers, &mut host);
    assert!(refused(
        "Note has been moved since, so that can't be undone."
    ));
    be_host_stack::flush();
    for (container, lists) in [(from, &[][..]), (to, &notes[..1]), (on, &notes[1..])] {
        wait_lists(container, lists);
    }
    for (note, parent) in notes.into_iter().zip([to, on]) {
        assert_eq!(parent_now(note), Some(BlockParent::Block(parent)));
    }
}

use super::*;

/// Two notes that went to another presentation in one move, as cards dragged together do, go back
/// together and come again together, their parents with them, and a link among them without its block.
#[test]
fn a_move_of_several_blocks_is_taken_back_whole() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let [from, to, home] = ["From", "To", "Home"].map(presentation);
    let (mut transfers, mut host) = (Transfers::default(), Typed::default());
    let notes = [(); 2].map(|()| note_in(to, &mut transfers, &mut host));
    let linked = note_in(home, &mut transfers, &mut host);
    transfers.queue_placement(&mut host, linked, NOTE, to, true);
    step_until(&mut transfers, &mut host, "linked it", str::is_empty);
    let all = [notes[0], notes[1], linked];
    wait_lists(to, &all);

    let moved = BlockMove {
        id: Uuid::new_v4(),
        blocks: all
            .map(|block| MovedBlock {
                block,
                parent: (block != linked).then_some(DeletedFrom::Block(from)),
            })
            .to_vec(),
        from: Some(from),
        to,
    };
    for (step, holds, empty) in [(MoveStep::Undone, from, to), (MoveStep::Redone, to, from)] {
        transfers.queue_step(&mut host, moved.clone(), step);
        step_until(&mut transfers, &mut host, "stepped it", str::is_empty);
        wait_lists(holds, &all);
        wait_lists(empty, &[]);
        for note in notes {
            assert_eq!(parent_now(note), Some(BlockParent::Block(holds)));
        }
        assert_eq!(parent_now(linked), Some(BlockParent::Block(home)));
    }
}

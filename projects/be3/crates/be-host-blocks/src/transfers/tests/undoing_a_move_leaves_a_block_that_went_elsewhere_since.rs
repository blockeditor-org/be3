use super::*;

/// A note moved on to a third presentation stays there when the first one's part of its first move
/// is undone, as an undo leaves alone what changed since, and the person is told.
#[test]
fn undoing_a_move_leaves_a_block_that_went_elsewhere_since() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let [first, second, third] = ["First", "Second", "Third"].map(presentation);
    let (mut transfers, mut host) = (Transfers::default(), Typed::default());
    let note = note_in(first, &mut transfers, &mut host);
    for (from, to) in [(first, second), (second, third)] {
        let source = SidebarDragSource::Block(from);
        transfers.queue_move(&mut host, Change::own(), note, NOTE, source, to, false);
    }
    step_until(&mut transfers, &mut host, "moved it twice", str::is_empty);

    step_back(first, false, &mut transfers, &mut host);
    assert!(refused(
        "Note has been moved since, so that can't be undone."
    ));
    be_host_stack::flush();
    wait_lists(third, &[note]);
    wait_lists(first, &[]);
    assert_eq!(parent_now(note), Some(BlockParent::Block(third)));

    for (undone, holds) in [(third, second), (second, first)] {
        step_back(undone, false, &mut transfers, &mut host);
        wait_lists(undone, &[]);
        wait_lists(holds, &[note]);
        assert_eq!(parent_now(note), Some(BlockParent::Block(holds)));
    }
}

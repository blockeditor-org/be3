use super::*;

/// A note moved out of a presentation that is then deleted stays where it went when the move is
/// undone there: back in it, it would be deleted too. The redo of that undo has nothing to do and
/// says nothing, and the next undo, the presentation restored, takes the move back.
#[test]
fn a_move_out_of_a_deleted_container_is_not_taken_back() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let [from, to] = ["From", "To"].map(presentation);
    let (mut transfers, mut host) = (Transfers::default(), Typed::default());
    let note = note_in(from, &mut transfers, &mut host);
    let source = SidebarDragSource::Block(from);
    transfers.queue_move(&mut host, Change::own(), note, NOTE, source, to, false);
    step_until(&mut transfers, &mut host, "moved it", str::is_empty);
    be_host_stack::set_parent(from, BlockParent::Detached);
    be_host_stack::wait_until("it is deleted", |shared| {
        shared.graph.deletions().root(from).map(|_| ())
    });

    step_back(to, false, &mut transfers, &mut host);
    assert!(refused("From is deleted, so Note can't go back into it."));
    be_host_stack::flush();
    wait_lists(to, &[note]);
    assert_eq!(parent_now(note), Some(BlockParent::Block(to)));

    let told = be_host_base::notices::shown().len();
    step_back(to, true, &mut transfers, &mut host);
    assert_eq!(be_host_base::notices::shown().len(), told);
    be_host_stack::set_parent(from, BlockParent::Root);
    be_host_stack::wait_until("it is restored", |shared| {
        shared.graph.deletions().root(from).is_none().then_some(())
    });
    step_back(to, false, &mut transfers, &mut host);
    wait_lists(from, &[note]);
    wait_lists(to, &[]);
}

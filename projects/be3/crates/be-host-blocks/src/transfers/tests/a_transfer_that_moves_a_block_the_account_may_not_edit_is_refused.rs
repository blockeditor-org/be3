use super::*;

/// A transfer that gives a block another parent changes the block itself, as setting its parent
/// does (`BlockCommand::SetParent`): a move that is not of a reference, a delete from the root,
/// and a placement that does not link it are refused when the account may only view the block,
/// though it may edit the containers. Reordering, placing into and copying into a container it
/// may only view are refused too.
#[test]
fn a_transfer_that_moves_a_block_the_account_may_not_edit_is_refused() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let folder = block("Open folder", BlockParent::Root);
    let viewed = block("Viewed folder", BlockParent::Root);
    let note = block("Viewed note", BlockParent::Root);
    let mut transfers = Transfers::default();
    let mut host = Untouched;
    let note_type = Uuid::from_u128(0xa);
    be_host_stack::simulate_access(note, Some(Access::View));
    be_host_stack::simulate_access(viewed, Some(Access::View));

    let moved = "Viewed note can't be moved: you can't edit it.";
    transfers.queue_move(
        &mut host,
        Change::own(),
        note,
        note_type,
        SidebarDragSource::Root,
        folder,
        false,
    );
    assert!(refused(moved), "a move out of the root");
    be_host_base::notices::clear();
    // A reference out of the root still detaches the block.
    transfers.queue_move(
        &mut host,
        Change::own(),
        note,
        note_type,
        SidebarDragSource::Root,
        folder,
        true,
    );
    assert!(refused(moved), "a reference out of the root");
    be_host_base::notices::clear();
    transfers.queue_delete(
        &mut host,
        Change::own(),
        note,
        note_type,
        SidebarDragSource::Root,
    );
    assert!(refused(moved), "a delete from the root");
    be_host_base::notices::clear();
    transfers.queue_placement(&mut host, Change::own(), note, note_type, folder, false);
    assert!(refused(moved), "a placement that is not a link");

    transfers.queue_reorder(
        &mut host,
        Reordering {
            child: folder,
            parent: viewed,
            after: None,
        },
        None,
    );
    assert!(refused("Viewed folder can't move Open folder within it"));
    transfers.queue_placement(&mut host, Change::own(), folder, note_type, viewed, true);
    assert!(refused("Viewed folder can't hold Open folder"));
    transfers.queue_copy(&mut host, folder, viewed);
    assert!(refused("Viewed folder can't take its own copy"));
    assert!(transfers.is_empty(), "nothing queued");
    be_host_stack::forget_simulated_access();
}

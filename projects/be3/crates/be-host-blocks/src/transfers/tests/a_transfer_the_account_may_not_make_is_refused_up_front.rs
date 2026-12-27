use super::*;

/// A move out of or into a container, a delete from it and a restore of a deleted block each
/// edit a block, so the account's access to it (`be_host_stack::access`, under any simulated)
/// is checked before anything is asked of its type: one it may only view is refused, saying so
/// as the type's refusal does, and nothing is queued.
#[test]
fn a_transfer_the_account_may_not_make_is_refused_up_front() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let folder = block("Read-only folder", BlockParent::Root);
    let elsewhere = block("Elsewhere", BlockParent::Root);
    let child = block("Kept note", BlockParent::Block(folder));
    let deleted = block("Deleted note", BlockParent::Root);
    let mut transfers = Transfers::default();
    let mut host = Untouched;

    be_host_stack::simulate_access(folder, Some(Access::View));
    transfers.queue_move(
        &mut host,
        Change::own(),
        child,
        Uuid::from_u128(0xa),
        SidebarDragSource::Block(folder),
        elsewhere,
        false,
    );
    assert!(refused("Read-only folder can't let go of Kept note"));
    transfers.queue_move(
        &mut host,
        Change::own(),
        elsewhere,
        Uuid::from_u128(0xa),
        SidebarDragSource::Root,
        folder,
        false,
    );
    assert!(refused("Read-only folder can't hold Elsewhere"));
    transfers.queue_delete(
        &mut host,
        Change::own(),
        child,
        Uuid::from_u128(0xa),
        SidebarDragSource::Block(folder),
    );
    assert!(transfers.is_empty(), "nothing queued");

    be_host_stack::simulate_access(deleted, Some(Access::View));
    // As Restore finds it the deleted block at the top of what it puts back.
    transfers.restore_root(&mut host, Change::own(), deleted);
    assert!(refused("Deleted note can't be restored"));
    assert!(transfers.is_empty());
    be_host_stack::forget_simulated_access();
}

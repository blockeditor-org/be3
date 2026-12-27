use super::*;

/// Only the signed-in account's own Unfiled is its own to edit whatever the stack says of it: a
/// block of Unfiled's type that is not the account's (another account's, or one it may only
/// view) is checked like any other container, so moving or placing a block into it is refused.
#[test]
fn another_unfiled_than_the_accounts_own_is_not_its_own_to_edit() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let note = block("Loose note", BlockParent::Root);
    let other = Uuid::new_v4();
    be_host_stack::create(
        other,
        be_block::UNFILED_TYPE,
        BlockParent::Root,
        be_block_content::BlockMetadata::named("Someone's Unfiled"),
        None,
        false,
    );
    be_host_stack::wait_until("the other Unfiled is listed", |_| {
        is_unfiled(other).then_some(())
    });
    assert_ne!(be_host_stack::unfiled(), Some(other));
    be_host_stack::simulate_access(other, Some(Access::View));
    let mut transfers = Transfers::default();
    let mut host = Untouched;

    transfers.queue_move(
        &mut host,
        Change::own(),
        note,
        Uuid::from_u128(0xa),
        SidebarDragSource::Root,
        other,
        false,
    );
    assert!(refused("Someone's Unfiled can't hold Loose note"));
    be_host_base::notices::clear();
    transfers.queue_placement(
        &mut host,
        Change::own(),
        note,
        Uuid::from_u128(0xa),
        other,
        true,
    );
    assert!(refused("Someone's Unfiled can't hold Loose note"));
    assert!(transfers.is_empty(), "nothing queued");
    be_host_stack::forget_simulated_access();
}

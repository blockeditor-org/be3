use super::*;

/// A move queued while the account could edit its destination is checked again as it runs:
/// one the account may no longer edit is refused, and the block goes back where it was.
#[test]
fn a_queued_move_is_checked_again_when_it_runs() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let folder = block("Open folder", BlockParent::Root);
    let note = block("Loose note", BlockParent::Root);
    let mut transfers = Transfers::default();
    let mut host = Typed::default();

    transfers.queue_move(
        &mut host,
        Change::own(),
        note,
        Uuid::from_u128(0xa),
        SidebarDragSource::Root,
        folder,
        false,
    );
    assert!(!transfers.is_empty());
    be_host_stack::simulate_access(folder, Some(Access::View));
    transfers.step(&mut host);
    assert!(refused("Open folder can't hold Loose note"));
    assert!(transfers.is_empty());
    assert_eq!(
        be_host_stack::node(note).and_then(|node| node.parent),
        Some(BlockParent::Root),
        "back where it was"
    );
    be_host_stack::forget_simulated_access();
}

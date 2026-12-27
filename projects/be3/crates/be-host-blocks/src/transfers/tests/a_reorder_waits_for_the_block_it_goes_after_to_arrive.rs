use std::time::Duration;

use super::*;

/// A reorder names the block its child goes after, which may still be moving in: until that move is
/// done it asks the container nothing, so it does not give up beside it.
#[test]
fn a_reorder_waits_for_the_block_it_goes_after_to_arrive() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let folder = block("Unknown folder", BlockParent::Root);
    let arriving = block("Arriving note", BlockParent::Root);
    let kept = block("Kept note", BlockParent::Block(folder));
    let mut transfers = Transfers::default();
    let mut host = Typed::default();
    let start = Duration::from_secs(100);

    transfers.queue_move(
        &mut host,
        Change::own(),
        arriving,
        Uuid::from_u128(0xa),
        SidebarDragSource::Root,
        folder,
        false,
    );
    transfers.queue_reorder(
        &mut host,
        Reordering {
            child: kept,
            parent: folder,
            after: Some(arriving),
        },
        None,
    );
    transfers.step_at(&mut host, start);
    transfers.step_at(&mut host, start + UNLISTED_WAIT);
    assert!(refused("Unknown folder can't hold Arriving note"));
    assert!(
        !refused("Unknown folder can't move Kept note within it"),
        "it has only now asked"
    );
    transfers.step_at(&mut host, start + UNLISTED_WAIT * 2);
    assert!(refused("Unknown folder can't move Kept note within it"));
    assert!(transfers.is_empty());
}

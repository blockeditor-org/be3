use std::time::Duration;

use super::*;

/// A placement of a block the graph never lists is dropped once it has waited `UNLISTED_WAIT`
/// by the frame clock, saying so, and no longer marks the block as being placed.
#[test]
fn a_placement_that_waits_too_long_for_its_block_is_dropped() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let folder = block("Open folder", BlockParent::Root);
    let never = Uuid::new_v4();
    let mut transfers = Transfers::default();
    let mut host = Typed::default();
    let start = Duration::from_secs(100);

    transfers.queue_placement(
        &mut host,
        Change::own(),
        never,
        Uuid::from_u128(0xa),
        folder,
        false,
    );
    transfers.process_transfers_at(&mut host, start);
    transfers.process_transfers_at(&mut host, start + UNLISTED_WAIT - Duration::from_millis(1));
    assert!(!transfers.is_empty(), "it waits until the deadline");
    transfers.process_transfers_at(&mut host, start + UNLISTED_WAIT);
    assert!(transfers.is_empty(), "dropped at the deadline");
    assert!(refused("That block can't be moved: it never arrived."));
}

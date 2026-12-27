use super::*;

/// At most `MAX_UNLISTED` transfers wait for their blocks to be listed: one more is refused,
/// saying so, and not queued.
#[test]
fn no_more_than_so_many_transfers_wait_for_their_blocks() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let folder = block("Open folder", BlockParent::Root);
    let mut transfers = Transfers::default();
    let mut host = Typed::default();

    for _ in 0..MAX_UNLISTED {
        transfers.queue_placement(
            &mut host,
            Change::own(),
            Uuid::new_v4(),
            Uuid::from_u128(0xa),
            folder,
            false,
        );
    }
    assert!(be_host_base::notices::shown().is_empty());
    transfers.queue_placement(
        &mut host,
        Change::own(),
        Uuid::new_v4(),
        Uuid::from_u128(0xa),
        folder,
        false,
    );
    assert!(refused(
        "can't be moved yet: too many blocks are still being made."
    ));
    assert_eq!(
        transfers.blocks().filter(|block| *block != folder).count(),
        MAX_UNLISTED,
        "only the blocks that may wait are queued"
    );
}

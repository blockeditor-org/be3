use super::*;

/// A replica told to close takes no change: given one, it would answer that it was not made.
/// Who changes a block waits for it to go first, and opens it again.
#[test]
fn a_block_told_to_close_is_gone_once_waited_for() {
    with_test_types(|peer, shared, mut replicas| async move {
        let block = peer
            .create::<Tally>(BlockParent::Root)
            .await
            .expect("the tally is made");
        let ctx = (&peer, &shared);
        for _ in 0..2 {
            replicas
                .open(ctx, block, Tally::CONTENT_TYPE, false)
                .await
                .expect("the block opens");
            replicas.closed(ctx, block).await;
            assert!(replicas.is_open(block), "nobody told it to close");
            replicas.close(block);
            assert!(replicas.is_open(block), "it has yet to close");
            replicas.closed(ctx, block).await;
            assert!(!replicas.is_open(block));
        }
    });
}

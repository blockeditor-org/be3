use super::*;

/// A replica told to close takes no change: given one, it would answer that it was not made.
/// Who changes a block waits for it to go first (`closed`), and opens it again.
#[test]
fn a_change_made_as_its_block_closes_waits_for_it_to_open_again() {
    with_test_types(|peer, shared, mut replicas| async move {
        let block = peer
            .create::<Tally>(BlockParent::Root)
            .await
            .expect("the tally is made");
        let ctx = (&peer, &shared);
        for change in 0..2 {
            replicas.closed(ctx, block).await;
            assert!(!replicas.is_open(block), "it closed before change {change}");
            replicas
                .open(ctx, block, Tally::CONTENT_TYPE, false)
                .await
                .expect("the block opens");
            let grown = Tally {
                count: change + 1,
                ..Tally::default()
            };
            let replaced = be_sdk_type_api::Change::Replace(grown.encode());
            assert!(replicas.change(ctx, block, replaced).await);
            replicas.close(block);
            assert!(replicas.is_open(block), "it has yet to close");
        }
    });
}

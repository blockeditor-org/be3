use super::*;

/// A block the disk refuses to keep is told as failed, so it is neither sent nor shown, and the
/// same block can be made again.
#[tokio::test]
async fn a_creation_the_disk_refuses_leaves_nothing_and_can_be_made_again() {
    let harness = Harness::start().await;
    let ann = harness.owner("ann@example.com").await;
    let refs = refs::RefsDb::memory();
    let device = Peer::connect(harness.config(&ann, &refs), MemoryStore::new())
        .await
        .unwrap();
    let block = Uuid::now_v7();
    let metadata = BlockMetadata::named("Note");
    let make = || {
        device.keep_creation(
            block,
            TextContent::CONTENT_TYPE,
            BlockParent::Root,
            &metadata,
            false,
        )
    };
    let waited = device.pending().operations;
    refs.refuse(refs::Table::Outbox, true);
    make().await.unwrap_err();
    refs.refuse(refs::Table::Outbox, false);
    assert_eq!(device.pending().operations, waited);
    assert_eq!(device.known_summary(block), None);

    make().await.unwrap();
    device.drain(|_| false).await.unwrap();
    assert_eq!(device.pending().operations, waited);
    let made = device.summary(block).await.unwrap();
    assert_eq!(made.id, block);
}

use super::*;

use crate::transfer::SavedBlock;

/// An import is kept in one commit: one the disk refuses is told for each block as the disk's, and
/// none of it is left, to be sent or shown.
#[tokio::test]
async fn an_import_the_disk_refuses_sends_nothing() {
    let harness = Harness::start().await;
    let ann = harness.owner("ann@example.com").await;
    let refs = refs::RefsDb::memory();
    let device = Peer::connect(harness.config(&ann, &refs), MemoryStore::new())
        .await
        .unwrap();
    let blocks: Vec<_> = (0..3)
        .map(|n| {
            let saved = SavedBlock {
                id: Uuid::now_v7(),
                block_type: TextContent::CONTENT_TYPE,
                parent: None,
                metadata: BlockMetadata::named("Note"),
                references: Vec::new(),
                content: Some(TextBlock::of(&format!("note {n}")).encode()),
                log: Vec::new(),
            };
            (saved, BlockParent::Root)
        })
        .collect();
    let waited = device.pending().operations;
    refs.refuse(refs::Table::Outbox, true);
    let mut failed = 0;
    let queued = device
        .queue_import(
            &blocks,
            |_, imported| failed += usize::from(matches!(imported, Err(ClientError::Store(_)))),
            async || {},
        )
        .await;
    refs.refuse(refs::Table::Outbox, false);
    assert_eq!((failed, queued.blocks().count()), (3, 0));
    assert_eq!(device.pending().operations, waited);
    for (saved, _) in &blocks {
        assert_eq!(device.known_summary(saved.id), None);
        assert_eq!(device.local_head(saved.id), None);
    }
}

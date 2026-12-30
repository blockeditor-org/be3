use super::*;

use crate::transfer::SavedBlock;

/// A block that cannot be made takes the rest of its tree with it, and nothing of another's.
#[tokio::test]
async fn an_import_keeps_a_tree_whole_or_not_at_all() {
    let harness = Harness::start().await;
    let ann = harness.owner("ann@example.com").await;
    let refs = refs::RefsDb::memory();
    let device = Peer::connect(harness.config(&ann, &refs), MemoryStore::new())
        .await
        .unwrap();
    let saved = |id, parent| SavedBlock {
        id,
        block_type: TextContent::CONTENT_TYPE,
        parent,
        metadata: BlockMetadata::named("Note"),
        references: Vec::new(),
        content: Some(TextBlock::of("note").encode()),
        log: Vec::new(),
    };
    let [taken, top, first, last, other] = [(); 5].map(|()| Uuid::now_v7());
    let answers = import_one(&device, saved(taken, None)).await;
    assert!(answers.iter().all(Result::is_ok), "{answers:?}");

    let blocks = [
        (saved(top, None), BlockParent::Root),
        (saved(first, Some(0)), BlockParent::Block(top)),
        (saved(taken, Some(0)), BlockParent::Block(top)),
        (saved(last, Some(1)), BlockParent::Block(first)),
        (saved(other, None), BlockParent::Root),
    ];
    let mut failed = Vec::new();
    let queued = device
        .queue_import(
            &blocks,
            |block, imported| failed.push((block, imported.expect_err("it is not kept"))),
            async || {},
        )
        .await;
    let ids: Vec<_> = failed.iter().map(|(block, _)| *block).collect();
    assert_eq!(ids, [taken, top, first, last]);
    assert!(matches!(
        failed[0].1,
        ClientError::Refused(ErrorCode::BlockAlreadyExists, _)
    ));
    assert_eq!(queued.blocks().collect::<Vec<_>>(), [other]);
    for lost in [top, first, last] {
        assert_eq!(device.known_summary(lost), None);
        assert_eq!(device.local_head(lost), None);
    }
}

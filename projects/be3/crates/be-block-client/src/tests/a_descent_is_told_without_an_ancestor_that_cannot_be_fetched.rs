use super::*;

use be_block_commit::CommitId;

/// As offline, where another device's concurrent commit was never fetched: the block's own history
/// is all here, and tells.
#[tokio::test]
async fn a_descent_is_told_without_an_ancestor_that_cannot_be_fetched() {
    let harness = Harness::start().await;
    let owner = harness.owner("writer@example.com").await;
    let folder = workspace(&owner, "Notes").await;
    let (store, refs) = (MemoryStore::new(), refs::RefsDb::memory());
    let online = harness.device(&owner, &refs, &store).await;
    let block = online
        .create::<TextContent>(BlockParent::Block(folder))
        .await
        .unwrap();
    let saved = online
        .save(block, &TextBlock::of("one"), None)
        .await
        .unwrap();
    let head = saved.published().expect("the edit is published");
    drop(online);

    let offline = harness.offline(&owner, &refs, &store);
    let elsewhere = CommitId::from_hash(Hash::of(b"never fetched here"));
    assert!(!offline.descends(head, elsewhere).await.unwrap());
    assert!(offline.descends(elsewhere, head).await.is_err());
    harness.stop().await;
}

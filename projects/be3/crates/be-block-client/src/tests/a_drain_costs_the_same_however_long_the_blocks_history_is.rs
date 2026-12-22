use super::*;

/// Each edit sent has the ones built on it still waiting, and they are known not to be in what
/// the server now holds without reading its history for them.
#[tokio::test]
async fn a_drain_costs_the_same_however_long_the_blocks_history_is() {
    let harness = Harness::start().await;
    let owner = harness.owner("writer@example.com").await;
    let folder = workspace(&owner, "Notes").await;
    let mut looked = Vec::new();
    for commits in [2, 20] {
        let store = Counting::default();
        let refs = refs::RefsDb::memory();
        let online = harness.device(&owner, &refs, &store).await;
        let block = online
            .create::<TextContent>(BlockParent::Block(folder))
            .await
            .unwrap();
        let mut head = None;
        for commit in 0..commits {
            let content = TextBlock::of(&format!("online {commit}"));
            let saved = online.save(block, &content, head).await.unwrap();
            head = saved.published();
        }
        drop(online);

        let offline = harness.offline(&owner, &refs, &store);
        for commit in 0..3 {
            let content = TextBlock::of(&format!("offline {commit}"));
            let saved = offline.save(block, &content, head).await.unwrap();
            assert!(matches!(saved, Saved::Kept(_)), "{saved:?}");
            head = offline.local_head(block);
        }
        assert_eq!(offline.pending_commits(block).len(), 3);
        harness.reconnect(&offline, owner.token()).await;
        let before = store.looked();
        let drained = offline.drain(|_| false).await.unwrap();
        looked.push(store.looked() - before);
        let head = head.expect("the last edit's commit");
        assert_eq!(drained, [Drained::Published { block, head }]);
        assert_eq!(offline.pending(), refs::PendingCounts::default());
        assert_eq!(offline.known_remote_head(block), Some(head));
    }
    assert_eq!(looked[0], looked[1], "objects looked for or read");
    harness.stop().await;
}

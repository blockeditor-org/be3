use super::*;

use be_block_commit::Commit;

#[tokio::test]
async fn a_descent_costs_the_same_however_long_the_blocks_history_is() {
    let harness = Harness::start().await;
    let owner = harness.owner("writer@example.com").await;
    let folder = workspace(&owner, "Notes").await;
    let mut looked = Vec::new();
    for commits in [6, 20] {
        let store = Counting::default();
        let refs = refs::RefsDb::memory();
        let device = harness.device(&owner, &refs, &store).await;
        let block = device
            .create::<TextContent>(BlockParent::Block(folder))
            .await
            .unwrap();
        let mut heads = Vec::new();
        for commit in 0..commits {
            let content = TextBlock::of(&format!("edit {commit}"));
            let head = heads.last().copied();
            let saved = device.save(block, &content, head).await.unwrap();
            heads.push(saved.published().expect("the edit is published"));
        }
        let [.., before, last] = heads[..] else {
            unreachable!("it has more commits than two")
        };
        let key = device.sealing_key(block).await.unwrap();
        let aside = Commit {
            time: 1,
            ..device.commits().get(last).unwrap()
        };
        let aside = device.commits().put(key, &aside).unwrap();
        let start = store.looked();
        assert!(device.descends(last, before).await.unwrap());
        assert!(!device.descends(before, last).await.unwrap());
        assert!(!device.descends(last, aside).await.unwrap());
        looked.push(store.looked() - start);
    }
    assert_eq!(looked[0], looked[1], "objects looked for or read");
    harness.stop().await;
}

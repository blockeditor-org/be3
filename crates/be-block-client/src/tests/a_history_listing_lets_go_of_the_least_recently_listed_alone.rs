use super::*;

/// A peer keeps the server histories of the last `LISTED_HISTORIES` blocks it listed: listing
/// one more lets go of the least recently listed alone, and detaching from the server lets go of
/// them all, since another connection may be another server's.
#[tokio::test]
async fn a_history_listing_lets_go_of_the_least_recently_listed_alone() {
    let harness = Harness::start().await;
    let author = harness.owner("keeper@example.com").await;
    let mut blocks = Vec::new();
    for step in 0..17 {
        let block = author
            .create::<ImageContent>(BlockParent::Root)
            .await
            .unwrap();
        author
            .save(block, &image("draft.png", 3_000, step + 1), None)
            .await
            .unwrap();
        blocks.push(block);
    }
    for block in &blocks[..16] {
        author.history(*block).await.unwrap();
    }
    // The first, listed again, is the most recent: the second is let go when a 17th is listed.
    author.history(blocks[0]).await.unwrap();
    author.history(blocks[16]).await.unwrap();
    let mut kept = author.listed_history_blocks();
    kept.sort();
    let mut expected: Vec<Uuid> = blocks
        .iter()
        .copied()
        .filter(|block| *block != blocks[1])
        .collect();
    expected.sort();
    assert_eq!(kept, expected, "only the least recently listed was let go");

    author.detach();
    assert!(author.listed_history_blocks().is_empty());

    harness.stop().await;
}

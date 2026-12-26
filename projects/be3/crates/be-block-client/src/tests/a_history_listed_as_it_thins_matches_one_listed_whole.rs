use super::*;

/// A history listed again after each save asks only for what changed since (`Query::History`),
/// and publishing thins out entries it listed before: what it lists is still exactly what the
/// server answers asked for the whole history afresh, head included.
#[tokio::test]
async fn a_history_listed_as_it_thins_matches_one_listed_whole() {
    let harness = Harness::start().await;
    let author = harness.owner("keeper@example.com").await;
    let block = author
        .create::<ImageContent>(BlockParent::Root)
        .await
        .unwrap();

    let mut head = None;
    let mut thinned = false;
    let mut listed_before: Vec<be_block_protocol::HistoryEntry> = Vec::new();
    for step in 0..10 {
        head = author
            .save(block, &image("draft.png", 3_000, step + 1), head)
            .await
            .unwrap()
            .published();
        let listed = author.history(block).await.unwrap();
        let whole = whole_history(&author, block).await;
        assert_eq!(listed, whole, "listed after save {step}");
        assert_eq!(listed[0].commit, head.unwrap());
        assert!(listed[0].head, "the newest entry is the head");
        thinned |= listed_before
            .iter()
            .any(|before| !listed.iter().any(|entry| entry.commit == before.commit));
        listed_before = listed;
    }
    assert!(thinned, "no save thinned out an entry listed before it");

    harness.stop().await;
}

async fn whole_history(
    peer: &Peer<MemoryStore>,
    block: Uuid,
) -> Vec<be_block_protocol::HistoryEntry> {
    let page = be_block_protocol::read::<be_block_protocol::HistoryPage, _>(
        &peer.connection(),
        Some(peer.organization()),
        be_block_protocol::Query::History { block, since: None },
    )
    .await
    .unwrap()
    .unwrap();
    assert!(page.whole);
    page.entries
}

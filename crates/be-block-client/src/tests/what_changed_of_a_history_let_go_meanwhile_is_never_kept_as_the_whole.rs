use super::*;

/// What changed after a listing that was let go while the page was on its way has nothing to
/// lie on: it is not kept as the whole history, and the next listing reads it whole.
#[tokio::test]
async fn what_changed_of_a_history_let_go_meanwhile_is_never_kept_as_the_whole() {
    let harness = Harness::start().await;
    let author = harness.owner("keeper@example.com").await;
    let block = author
        .create::<ImageContent>(BlockParent::Root)
        .await
        .unwrap();
    let head = author
        .save(block, &image("draft.png", 3_000, 1), None)
        .await
        .unwrap()
        .published();
    author.history(block).await.unwrap();
    let head = author
        .save(block, &image("draft.png", 3_000, 2), head)
        .await
        .unwrap()
        .published();
    let whole = |since: Option<Vec<u8>>| {
        be_block_protocol::read::<be_block_protocol::HistoryPage, _>(
            &author.connection(),
            Some(author.organization()),
            be_block_protocol::Query::History { block, since },
        )
    };
    let listed = whole(None).await.unwrap().unwrap();
    let base = listed.cursor.clone();
    author
        .save(block, &image("draft.png", 3_000, 3), head)
        .await
        .unwrap();
    let page = whole(Some(base.clone())).await.unwrap().unwrap();
    assert!(!page.whole);

    // The listing the page was asked after is not the one kept (here, none of this cursor).
    assert!(author.merged_history(block, Some(base), &page).is_none());
    assert!(
        !author.listed_history_blocks().contains(&block),
        "a page of changes is never kept as the whole history"
    );
    let listed: Vec<_> = author.history(block).await.unwrap();
    assert_eq!(listed, whole(None).await.unwrap().unwrap().entries);

    harness.stop().await;
}

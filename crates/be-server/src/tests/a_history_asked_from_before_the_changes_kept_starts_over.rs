use super::*;

/// A history asked after a cursor the server has let go of the changes since (more than a
/// block's `HISTORY_CHANGES`) is answered whole, as a listing from scratch.
#[tokio::test]
async fn a_history_asked_from_before_the_changes_kept_starts_over() {
    let harness = Harness::start().await;
    let mut client = harness.member("historian@example.com").await;
    let account = client.id();
    client.organization("notes").await;
    let author = Author::new(account);
    let block = client.create_block(BlockParent::Root).await;

    let mut head = None;
    let mut listed = None;
    for step in 0..8 {
        let time = minutes_ago(20 - step);
        let text = format!("draft {step}\n");
        let (commit, chunks) = author.compose(text.as_bytes(), time, head);
        let _ = client
            .publish(&author, block, commit, chunks, head, time)
            .await;
        head = Some(commit);
        if step == 0 {
            listed = Some(client.history_since(block, None).await);
        }
    }
    let listed = listed.unwrap();
    let page = client
        .history_since(block, Some(listed.cursor.clone()))
        .await;
    assert!(
        page.whole,
        "a cursor from before the changes kept was answered as a delta: {page:?}"
    );
    assert_eq!(page.entries, client.history(block).await);
    assert_eq!(page.head, head);
    assert!(page.removed.is_empty());

    harness.stop().await;
}

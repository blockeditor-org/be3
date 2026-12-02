use super::*;

use be_block_commit::MINUTE;

/// A commit thinned out of a block's history after a listing is told as removed in the page of
/// what changed, beside the one that replaced it, and a publish to another block, here or in
/// another organization, changes nothing of it.
#[tokio::test]
async fn a_history_delta_holds_what_thinning_removed() {
    let harness = Harness::start().await;
    let mut client = harness.member("keeper@example.com").await;
    client.organization("notes").await;
    let author = Author::new(client.id());
    let block = client.create_block(BlockParent::Root).await;
    let neighbour = client.create_block(BlockParent::Root).await;
    // Half an hour ago, where the policy keeps one state per minute: both commits land in it.
    let minute = (be_block_commit::now_milliseconds() / MINUTE - 30) * MINUTE;

    let (first, chunks) = author.compose(b"a first draft\n", minute, None);
    let _ = client
        .publish(&author, block, first, chunks, None, minute)
        .await;
    let listed = client.history_since(block, None).await;

    let (other, chunks) = author.compose(b"elsewhere\n", minute, None);
    let _ = client
        .publish(&author, neighbour, other, chunks, None, minute)
        .await;
    let mut stranger = harness.member("stranger@example.com").await;
    stranger.organization("elsewhere").await;
    let theirs = Author::new(stranger.id());
    let far = stranger.create_block(BlockParent::Root).await;
    let (far_commit, chunks) = theirs.compose(b"far away\n", minute, None);
    let _ = stranger
        .publish(&theirs, far, far_commit, chunks, None, minute)
        .await;
    let unchanged = client
        .history_since(block, Some(listed.cursor.clone()))
        .await;
    assert!(!unchanged.whole && unchanged.entries.is_empty() && unchanged.removed.is_empty());
    assert_eq!(
        unchanged.cursor, listed.cursor,
        "other blocks' publishes leave the cursor"
    );

    let (second, chunks) = author.compose(b"a second draft\n", minute + 1_000, Some(first));
    let _ = client
        .publish(&author, block, second, chunks, Some(first), minute + 1_000)
        .await;
    let changed = client
        .history_since(block, Some(listed.cursor.clone()))
        .await;
    assert!(!changed.whole);
    assert_eq!(
        changed
            .entries
            .iter()
            .map(|entry| entry.commit)
            .collect::<Vec<_>>(),
        [second]
    );
    assert_eq!(
        changed.removed,
        [first],
        "the commit replaced in its minute is told as removed"
    );
    assert_eq!(
        client
            .history(block)
            .await
            .iter()
            .map(|entry| entry.commit)
            .collect::<Vec<_>>(),
        [second],
        "as a whole listing reads it"
    );

    harness.stop().await;
}

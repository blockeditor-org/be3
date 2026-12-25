use super::*;

/// Its parent's next head, published on another device's word, says whether it is in there. A
/// device killed before its parent's edit was published leaves the block waiting, not deleted,
/// across a restart of the server too.
#[tokio::test]
async fn a_new_child_is_deleted_only_by_a_head_of_its_parent_that_lacks_it() {
    let harness = Harness::start().await;
    let mut client = harness.member("author@example.com").await;
    let account = client.id();
    let organization = client.organization("notes").await;
    let token = client.token.clone();
    let folder = client.create_block(BlockParent::Root).await;
    let first = client.create_block(BlockParent::Block(folder)).await;
    let (author, head) = client.lists(account, folder, vec![first]).await;
    let second = client.create_block(BlockParent::Block(folder)).await;
    let summary = |listed: &[BlockSummary], block| {
        let found = listed.iter().find(|summary| summary.id == block);
        found.cloned().expect("the folder's child is listed")
    };
    let listed = client.list(BlockParent::Block(folder)).await;
    assert_eq!(summary(&listed, first).unplaced, None);
    assert!(summary(&listed, second).unplaced.is_some());
    assert!(listed.iter().all(|child| child.held), "neither is deleted");

    let harness = harness.restart().await;
    let mut client = harness.second_connection(&token, organization).await;
    let again = client.list(BlockParent::Block(folder)).await;
    assert_eq!(again, listed, "a restart changes nothing of it");

    client.follow(folder).await;
    let (next, chunks) = author.compose(b"without it\n", 2_000, Some(head));
    let published = client
        .publish(&author, folder, next, chunks, Some(head), 2_000)
        .await;
    assert!(published.is_ok(), "{published:?}");
    client.heard_change(second, |changed| !changed.held).await;
    harness.stop().await;
}

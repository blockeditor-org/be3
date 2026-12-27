use be_block_protocol::ChangeCursor;

use super::*;

/// A page looks at only so many changes in tests (`MAX_SCANNED`): the changes of a small tree
/// come in one however many blocks elsewhere changed, as it looks at no more than the tree holds.
#[tokio::test]
async fn a_small_trees_changes_are_read_past_none_of_the_others() {
    let harness = Harness::start().await;
    let mut owner = harness.member("owner@example.com").await;
    owner.organization("notes").await;
    let other = owner.create_block(BlockParent::Root).await;
    let tree = owner.create_block(BlockParent::Root).await;
    for _ in 0..20 {
        owner.create_block(BlockParent::Block(other)).await;
    }
    let last = owner.create_block(BlockParent::Block(tree)).await;

    let page = owner
        .call(|peer| {
            peer.ask::<be_block_protocol::ChangedPage>(
                be_block_protocol::Query::Tree {
                    entry: tree,
                    after: ChangeCursor {
                        changed: 0,
                        block: Uuid::max(),
                    },
                    limit: 100,
                },
                false,
            )
        })
        .await
        .expect("changed-since failed");
    let changed: Vec<Uuid> = page.summaries.iter().map(|summary| summary.id).collect();
    assert_eq!(changed, [tree, last]);
    assert_eq!(page.next, None);
}

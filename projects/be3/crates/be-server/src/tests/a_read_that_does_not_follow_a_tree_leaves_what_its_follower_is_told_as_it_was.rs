use super::*;

/// A device reads a tree it follows for more than what it shows (the names in it, its search
/// index). Such a read that takes a change first must not stand for the follower's own, which
/// would then never hear of it.
#[tokio::test]
async fn a_read_that_does_not_follow_a_tree_leaves_what_its_follower_is_told_as_it_was() {
    let harness = Harness::start().await;
    let mut writer = harness.member("author@example.com").await;
    let organization = writer.organization("notes").await;
    let folder = writer.create_block(BlockParent::Root).await;
    let mut follower = harness
        .second_connection(&writer.token.clone(), organization)
        .await;
    follower.follow(folder).await;

    let first = writer.create_block(BlockParent::Block(folder)).await;
    let Notice::TreeAdvanced { .. } = follower.graph_change().await else {
        panic!("a follower is told that its tree advanced");
    };
    let page = follower
        .call(|peer| {
            peer.ask::<be_block_protocol::ChangedPage>(
                be_block_protocol::Query::Tree {
                    entry: folder,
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
        .expect("the tree is read");
    assert!(page.next.is_none() && page.summaries.iter().any(|summary| summary.id == first));

    // Told already, the follower has yet to read as far as the first change.
    let second = writer.create_block(BlockParent::Block(folder)).await;
    writer.round_trip().await;
    follower.round_trip().await;
    let told = |notice: &Notice| matches!(notice, Notice::TreeAdvanced { .. });
    assert!(
        !follower.notifications.iter().any(told),
        "the other read stands for none of the follower's"
    );

    let (summaries, _) = follower.read_changes(folder).await;
    for block in [first, second] {
        assert!(summaries.iter().any(|summary| summary.id == block));
    }
    let third = writer.create_block(BlockParent::Block(folder)).await;
    follower
        .heard_change(third, |summary| summary.id == third)
        .await;

    harness.stop().await;
}

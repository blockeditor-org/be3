use super::*;

use be_type_text::{TextBlock, TextContent};

/// The block's child was added and dropped again since its head: only another head says that it
/// is deleted.
#[tokio::test]
async fn a_seal_that_leaves_out_a_new_child_makes_a_head_though_it_changes_nothing() {
    let harness = Harness::start().await;
    let peer = harness.owner("author@example.com").await;
    let parent = peer.create::<TextContent>(BlockParent::Root).await.unwrap();
    let content = TextBlock::of("the same");
    peer.save(parent, &content, None).await.unwrap();
    let first = peer.local_head(parent);
    let child = peer
        .create::<TextContent>(BlockParent::Block(parent))
        .await
        .unwrap();
    assert!(peer.summary(child).await.unwrap().held);

    let saved = peer.save(parent, &content, first).await.unwrap();
    let Saved::Published(second) = saved else {
        panic!("no head was made: {saved:?}");
    };
    let another = harness.second(&peer).await;
    assert!(!another.summary(child).await.unwrap().held);
    assert_eq!(
        peer.save(parent, &content, Some(second)).await.unwrap(),
        Saved::Unchanged(second),
        "said once"
    );

    harness.stop().await;
}

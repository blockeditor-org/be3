use super::*;

use be_type_text::{TextBlock, TextContent};

/// The server names such a reader no head, and the one this device knew from before is none it
/// may read.
#[tokio::test]
async fn a_block_this_account_may_not_view_has_no_head() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let team = workspace(&owner, "Team").await;
    let note = owner
        .create::<TextContent>(BlockParent::Block(team))
        .await
        .unwrap();
    let saved = owner.save(note, &TextBlock::of("first"), None).await;
    let first = saved.unwrap().published().unwrap();
    let mut summary = owner.summary(note).await.unwrap();
    assert_eq!(owner.head_of(&summary), Some(first));
    summary.access = Access::KnowExists;
    summary.head = None;
    assert_eq!(owner.head_of(&summary), None);

    harness.stop().await;
}

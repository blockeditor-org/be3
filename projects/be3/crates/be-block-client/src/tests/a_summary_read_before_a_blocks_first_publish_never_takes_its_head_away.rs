use super::*;

use be_type_text::{TextBlock, TextContent};

/// As a folder made offline is read on reconnecting: made on the server, its content sent while
/// the answer was on its way. Without its head it would hold nothing.
#[tokio::test]
async fn a_summary_read_before_a_blocks_first_publish_never_takes_its_head_away() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let team = workspace(&owner, "Team").await;
    let note = owner
        .create::<TextContent>(BlockParent::Block(team))
        .await
        .unwrap();
    let stale = owner.summary(note).await.unwrap();
    assert_eq!(stale.head, None);
    let first = owner
        .save(note, &TextBlock::of("first"), None)
        .await
        .unwrap()
        .published()
        .unwrap();
    assert_eq!(owner.head_of(&stale), Some(first));

    harness.stop().await;
}

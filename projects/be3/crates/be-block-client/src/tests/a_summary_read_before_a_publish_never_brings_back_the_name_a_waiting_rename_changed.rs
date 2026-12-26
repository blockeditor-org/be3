use super::*;

use be_type_text::{TextBlock, TextContent};

/// A rename waits in the outbox on a commit the server took. A summary read before it did, and
/// heard after, whether it names no head yet or an older one, shows the new name.
#[tokio::test]
async fn a_summary_read_before_a_publish_never_brings_back_the_name_a_waiting_rename_changed() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let team = workspace(&owner, "Team").await;
    let note = owner
        .create::<TextContent>(BlockParent::Block(team))
        .await
        .unwrap();
    let mut stale = vec![owner.summary(note).await.unwrap()];
    let mut head = None;
    for text in ["one", "two"] {
        head = owner
            .save(note, &TextBlock::of(text), head)
            .await
            .unwrap()
            .published();
        stale.push(owner.summary(note).await.unwrap());
    }
    stale.pop();
    assert_eq!(owner.known_remote_head(note), head);
    let renamed = |metadata: &mut be_block_content::BlockMetadata| {
        metadata.define(&[be_block_content::NAME.definition(Some(&"Trip".to_owned()))]);
    };
    owner.keep_definition(note, renamed).await.unwrap();
    assert_eq!(owner.pending_commits(note).len(), 1);

    for summary in stale {
        let read = summary.head;
        let shown = owner.summary_with_outbox(summary.clone());
        let name = owner.metadata_of_summary(&shown).await.unwrap().name();
        assert_eq!(name.as_deref(), Some("Trip"), "read at {read:?}");
    }

    harness.stop().await;
}

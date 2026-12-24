use super::*;

use be_block_graph::Access;
use be_type_text::{TextBlock, TextContent};

/// A note made offline in a workspace this account may only view since is set aside, and offered
/// again once the workspace may be edited, though the server never had it to say so. Restored, what
/// this device then reads of it before the outbox drains does not set it aside again.
#[tokio::test]
async fn a_block_made_offline_where_access_was_lost_is_offered_and_restored_once_it_returns() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let member = harness.member(&owner, "member@example.com").await;
    let team = workspace(&owner, "Team").await;
    let public = owner.verified_identity(member.account()).unwrap();
    owner
        .share(team, member.account(), Access::Edit, &public)
        .await
        .unwrap();

    let refs = refs::RefsDb::memory();
    let store = MemoryStore::new();
    let laptop = harness.device(&member, &refs, &store).await;
    laptop.summary(team).await.unwrap();
    laptop.refresh_keys(None).await.unwrap();
    drop(laptop);

    let offline = harness.offline(&member, &refs, &store);
    let note = offline
        .create::<TextContent>(BlockParent::Block(team))
        .await
        .unwrap();
    let kept = offline
        .save(note, &TextBlock::of("written while away"), None)
        .await;
    assert!(matches!(kept, Ok(Saved::Kept(_))), "{kept:?}");

    owner
        .grant(team, member.account(), Access::View)
        .await
        .unwrap();
    harness.reconnect(&offline, member.token()).await;
    assert_eq!(
        offline.drain(|_| false).await.unwrap(),
        [Drained::Unsent { block: note }]
    );
    offline.summary(team).await.unwrap();
    let offered = || {
        let unsent = offline.unsent();
        assert_eq!(unsent.len(), 1);
        unsent[0].access.can_edit()
    };
    assert!(!offered(), "offered where it may not be made");
    let listed = offline.pending().unsent_revision;

    owner
        .grant(team, member.account(), Access::Edit)
        .await
        .unwrap();
    offline.summary(team).await.unwrap();
    assert!(offered(), "not offered though it may be made again");
    assert_ne!(
        offline.pending().unsent_revision,
        listed,
        "the list is not read again"
    );

    assert_eq!(offline.restore_unsent(note).unwrap(), [note]);
    let read = offline.summary(note).await.unwrap();
    offline.learn(&[read]).await.unwrap();
    assert!(offline.unsent().is_empty(), "set aside again as it is read");
    let drained = offline.drain(|_| false).await.unwrap();
    assert!(
        drained.contains(&Drained::Created { block: note }),
        "{drained:?}"
    );
    assert_eq!(text(&owner, note).await, "written while away");

    harness.stop().await;
}

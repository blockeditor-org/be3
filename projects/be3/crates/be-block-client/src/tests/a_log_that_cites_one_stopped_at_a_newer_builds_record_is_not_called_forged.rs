use super::*;

use be_type_workspace::FolderContent;

/// Carol edits a workspace, so she may move the note in it and host it, which the note's own log
/// does not say: a device whose read of the workspace's log stops at a record only a newer build
/// knows cannot tell, and says so rather than that the note's log or its host is forged.
#[tokio::test]
async fn a_log_that_cites_one_stopped_at_a_newer_builds_record_is_not_called_forged() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let carol = harness.member(&owner, "carol@example.com").await;
    let team = workspace(&owner, "Team").await;
    let folder = owner
        .create::<FolderContent>(BlockParent::Block(team))
        .await
        .unwrap();
    let note = owner
        .create::<TextContent>(BlockParent::Block(team))
        .await
        .unwrap();
    owner
        .grant(team, carol.account(), Access::Edit)
        .await
        .unwrap();
    owner.tend().await.unwrap();
    carol.refresh_keys(None).await.unwrap();
    let relay = harness.relay();
    let granted = owner.access_log(team).await.unwrap().pop().unwrap();
    relay.serve_as_newer(Some(&granted.record));
    // A device new to the logs: none of them is kept.
    let config = PeerConfig {
        url: relay.url(),
        ..harness.config(&owner, &refs::RefsDb::memory())
    };
    let fresh = Peer::connect(config, MemoryStore::new()).await.unwrap();
    let hosted = fresh.join_host(note, carol.account()).await;
    assert!(
        matches!(hosted, Err(ClientError::Newer(log)) if log == team),
        "{:?}",
        hosted.err()
    );
    carol
        .set_parent(note, BlockParent::Block(folder))
        .await
        .unwrap();
    let read = fresh.checked_access(note).await;
    assert!(
        matches!(read, Err(ClientError::Newer(log)) if log == team),
        "{read:?}"
    );

    relay.serve_as_newer(None);
    fresh.checked_access(note).await.unwrap();
    assert!(fresh.join_host(note, carol.account()).await.is_ok());

    harness.stop().await;
}

use super::*;

use be_block_graph::Access;

/// Whoever may share a block but was sealed its scope key so that it does not open makes the
/// block no other key to share it with, which those who hold the first would not have: it waits
/// for the one it has.
#[tokio::test]
async fn a_manager_who_does_not_open_a_blocks_scope_makes_it_no_other() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let manager = harness.member(&owner, "manager@example.com").await;
    let team = workspace(&owner, "Team").await;
    let identity = owner.verified_identity(manager.account()).unwrap();
    owner
        .share(team, manager.account(), Access::Manage, &identity)
        .await
        .unwrap();
    let key = owner.keys().scope_key(team).unwrap();
    let mut wrap = served_wrap(&harness, &owner, key, manager.account())
        .wrapped
        .remove(0);
    wrap.sealed = b"opens for nobody".to_vec();
    plant_wrap(&harness, owner.organization(), &wrap);

    let device = harness.second(&manager).await;
    let offered = device.offer_scope(team, Access::View).await;
    assert!(
        matches!(offered, Err(ClientError::Locked(block)) if block == team),
        "the device made the scope another key"
    );

    harness.stop().await;
}

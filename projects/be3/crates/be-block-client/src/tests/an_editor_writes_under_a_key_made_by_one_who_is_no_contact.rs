use super::*;

/// Two members of a workspace who are not each other's contacts edit one block. The key one of
/// them makes is the other's to write under, as the block's log, checked from the root they
/// pinned, grants its maker Edit. Once that maker may only view, one who had not taken it yet
/// makes a new one, as the log outdates it.
#[tokio::test]
async fn an_editor_writes_under_a_key_made_by_one_who_is_no_contact() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let maker = harness.member(&owner, "maker@example.com").await;
    let other = harness.member(&owner, "other@example.com").await;
    assert!(other.verified_identity(maker.account()).is_none());
    let block = workspace(&owner, "Team").await;
    let makers = owner.verified_identity(maker.account()).unwrap();
    let others = owner.verified_identity(other.account()).unwrap();
    for (peer, identity) in [(&maker, &makers), (&other, &others)] {
        owner
            .share(block, peer.account(), Access::Edit, identity)
            .await
            .unwrap();
        relayed(peer, block).await.unwrap();
    }

    makes_the_next_key(&owner, (maker.account(), &makers), &maker, block).await;
    relayed(&other, block).await.unwrap();

    makes_the_next_key(&owner, (maker.account(), &makers), &maker, block).await;
    owner
        .grant(block, maker.account(), Access::View)
        .await
        .unwrap();
    let theirs = maker.keys().scope_key(block).unwrap();
    relayed(&other, block).await.unwrap();
    let new = other.keys().scope_key(block);
    assert!(new.is_some_and(|new| new != theirs), "a new key");

    harness.stop().await;
}

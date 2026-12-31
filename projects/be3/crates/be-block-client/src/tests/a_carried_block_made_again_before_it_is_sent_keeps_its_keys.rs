use super::a_share_link_grants_view_to_an_account_no_one_granted::personal;
use super::*;

use be_type_text::TextContent;

/// A note waits to be made in a workspace that is there when a member is taken out of the
/// workspace, so its keys are made again as it is sent (`Peer::creation_now`): the one its history
/// is sealed under goes with it still, and what waits is sealed under the new one.
#[tokio::test]
async fn a_carried_block_made_again_before_it_is_sent_keeps_its_keys() {
    let harness = Harness::start().await;
    let owner = personal(&harness, "owner@example.com").await;
    let member = personal(&harness, "member@example.com").await;
    befriend(&owner, &member).await;
    let team = workspace(&owner, "Team").await;
    let identity = owner.verified_identity(member.account()).unwrap();
    owner
        .share(team, member.account(), Access::View, &identity)
        .await
        .unwrap();
    let (refs, store) = (refs::RefsDb::memory(), MemoryStore::new());
    let local = local_peer_with(Uuid::now_v7(), Uuid::now_v7(), &refs, &store);
    let note = local
        .create::<TextContent>(BlockParent::Root)
        .await
        .unwrap();
    saved(&local, note, &["one", "two"]).await;
    let key = local.keys().keys_of(note, KeyKind::Data)[0].id;
    let device = harness.device(&owner, &refs, &store).await;
    device.refresh_keys(None).await.unwrap();
    device
        .carry(&local, &[], &[(note, BlockParent::Block(team))])
        .await
        .unwrap();
    let first = device.keys().keys_of(note, KeyKind::Data);
    owner
        .grant(team, member.account(), Access::None)
        .await
        .unwrap();
    owner.rotate(team).await.unwrap();
    drop(device);
    let device = harness.device(&owner, &refs, &store).await;
    device.drain(|_| false).await.unwrap();
    assert_eq!(device.pending(), refs::PendingCounts::default());

    let phone = harness.second(&owner).await;
    assert_eq!(text(&phone, note).await, "two");
    let served = phone.keys().keys_of(note, KeyKind::Data);
    assert_eq!(served[0].id, key);
    assert_eq!(served.len(), 2);
    assert_ne!(served[1].id, first[1].id, "its keys were not made again");
    member.refresh_keys(None).await.unwrap();
    assert!(!member.keys().has(served[1].id));

    harness.stop().await;
}

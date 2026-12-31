use super::a_share_link_grants_view_to_an_account_no_one_granted::personal;
use super::*;

use be_type_text::TextContent;

/// A local account goes on under the key it attached a note with, which a member of the workspace
/// got there and still holds, taken out of it since. Attached again, with the server saying that it
/// has no such key, the key is not taken for a new one: what waits is sealed again under one the
/// member never had, and opens to the account's other devices.
#[tokio::test]
async fn what_is_carried_under_a_key_a_removed_member_holds_is_sealed_again() {
    let harness = Harness::start().await;
    let owner = personal(&harness, "owner@example.com").await;
    let member = personal(&harness, "member@example.com").await;
    befriend(&owner, &member).await;
    let (refs, store) = (refs::RefsDb::memory(), MemoryStore::new());
    let local = local_peer_with(Uuid::now_v7(), Uuid::now_v7(), &refs, &store);
    let team = workspace(&local, "Team").await;
    let note = local
        .create::<TextContent>(BlockParent::Block(team))
        .await
        .unwrap();
    let key = local.keys().keys_of(note, KeyKind::Data)[0].id;
    let tree = [(team, BlockParent::Root), (note, BlockParent::Block(team))];
    let device = harness.device(&owner, &refs, &store).await;
    device.carry(&local, &[], &tree).await.unwrap();
    device.drain(|_| false).await.unwrap();
    let identity = owner.verified_identity(member.account()).unwrap();
    owner.refresh_keys(None).await.unwrap();
    owner
        .share(team, member.account(), Access::View, &identity)
        .await
        .unwrap();
    member.refresh_keys(None).await.unwrap();
    assert!(member.keys().has(key));
    owner
        .grant(team, member.account(), Access::None)
        .await
        .unwrap();
    owner.rotate(team).await.unwrap();

    let made = saved(&local, note, &["made since"]).await[0];
    assert_eq!(
        local.commits().vault().sealed_under(made.hash()).unwrap(),
        key
    );
    let database = harness.database();
    for forget in [
        "DELETE FROM wrapped_keys WHERE key_id = ?1",
        "DELETE FROM keys WHERE id = ?1",
    ] {
        assert!(database.execute(forget, [key.to_string()]).unwrap() > 0);
    }
    drop(database);
    let device = harness
        .device(&owner, &refs::RefsDb::memory(), &store)
        .await;
    device.carry(&local, &[], &tree).await.unwrap();
    let drained = device.drain(|_| false).await.unwrap();
    let head = device.local_head(note).unwrap();
    assert_ne!(head, made, "{drained:?}");
    let under = device.commits().vault().sealed_under(head.hash()).unwrap();
    assert!(
        !member.keys().has(under),
        "sealed under a key the member holds"
    );
    assert_eq!(
        text(&harness.second(&owner).await, note).await,
        "made since"
    );

    harness.stop().await;
}

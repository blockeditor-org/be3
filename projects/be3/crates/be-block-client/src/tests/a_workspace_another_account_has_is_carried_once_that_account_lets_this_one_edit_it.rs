use super::a_share_link_grants_view_to_an_account_no_one_granted::personal;
use super::*;

use be_type_text::TextContent;

/// A workspace attached to one account and detached from it is that account's on the server, so
/// another account can not have it under its ids. Let edit it, that one brings what the local
/// account made of it since.
#[tokio::test]
async fn a_workspace_another_account_has_is_carried_once_that_account_lets_this_one_edit_it() {
    let harness = Harness::start().await;
    let alice = personal(&harness, "alice@example.com").await;
    let bob = personal(&harness, "bob@example.com").await;
    let store = MemoryStore::new();
    let refs = refs::RefsDb::memory();
    let local = local_peer_with(Uuid::now_v7(), Uuid::now_v7(), &refs, &store);
    let team = workspace(&local, "Team").await;
    let note = local
        .create::<TextContent>(BlockParent::Block(team))
        .await
        .unwrap();
    let one = saved(&local, note, &["one"]).await[0];
    let alices = harness.device(&alice, &refs, &store).await;
    carry(
        &local,
        &alices,
        &[(team, BlockParent::Root), (note, BlockParent::Block(team))],
    )
    .await
    .unwrap();
    alices.drain(|_| false).await.unwrap();
    let off = local_peer_with(Uuid::now_v7(), Uuid::now_v7(), &refs, &store);
    carry(
        &alices,
        &off,
        &[(team, BlockParent::Root), (note, BlockParent::Block(team))],
    )
    .await
    .unwrap();
    let ours = saved_from(&off, note, Some(one), &["one, and more"]).await[0];

    // Not Bob's to have while it is Alice's.
    let bobs = refs::RefsDb::memory();
    let refused = harness.device(&bob, &bobs, &store).await;
    carry(
        &off,
        &refused,
        &[(team, BlockParent::Root), (note, BlockParent::Block(team))],
    )
    .await
    .unwrap();
    assert_eq!(
        refused.drain(|_| false).await.unwrap(),
        [
            Drained::SetAside {
                block: team,
                why: Aside::Refused(be_block_protocol::ErrorCode::BlockAlreadyExists)
            },
            Drained::Unsent { block: note }
        ]
    );

    befriend(&alice, &bob).await;
    alice.refresh_keys(None).await.unwrap();
    let identity = alice.verified_identity(bob.account()).unwrap();
    alice
        .share(team, bob.account(), Access::Edit, &identity)
        .await
        .unwrap();
    for unsent in refused.unsent() {
        let gone = refused.discard_unsent(unsent.block, unsent.refused);
        assert_eq!(gone.unwrap(), [(unsent.block, true)]);
        refused.replica_gone(unsent.block);
    }
    drop(refused);
    let device = harness.device(&bob, &bobs, &store).await;
    carry(
        &off,
        &device,
        &[(team, BlockParent::Root), (note, BlockParent::Block(team))],
    )
    .await
    .unwrap();
    assert_eq!(
        device.drain(|_| false).await.unwrap(),
        [Drained::Published {
            block: note,
            head: ours
        }]
    );
    assert_eq!(text(&bob, note).await, "one, and more");
    // The key both sides had is not taken for one made for the workspace Bob was refused.
    let key = off.keys().keys_of(note, KeyKind::Data)[0].id;
    let scope = device.keys().scope_key(team).unwrap();
    assert!(device.keys().wrap(key, scope).is_ok());

    harness.stop().await;
}

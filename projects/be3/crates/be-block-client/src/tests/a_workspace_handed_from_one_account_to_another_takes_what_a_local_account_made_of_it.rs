use super::a_share_link_grants_view_to_an_account_no_one_granted::personal;
use super::*;

use be_type_text::TextContent;

/// A workspace attached to one account and detached from it is that account's on the server, so
/// another account can not have it under its ids. Handed over (`Peer::transfer`), it is one block's
/// ownership that moves, and what the local account made of it since goes into it.
#[tokio::test]
async fn a_workspace_handed_from_one_account_to_another_takes_what_a_local_account_made_of_it() {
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
    alices
        .carry(
            &local,
            &[],
            &[(team, BlockParent::Root), (note, BlockParent::Block(team))],
        )
        .await
        .unwrap();
    alices.drain(|_| false).await.unwrap();
    let off = local_peer_with(Uuid::now_v7(), Uuid::now_v7(), &refs, &store);
    off.carry(
        &alices,
        &[],
        &[(team, BlockParent::Root), (note, BlockParent::Block(team))],
    )
    .await
    .unwrap();
    let ours = saved_from(&off, note, Some(one), &["one, and more"]).await[0];

    // Not Bob's to have while it is Alice's.
    let bobs = refs::RefsDb::memory();
    let refused = harness.device(&bob, &bobs, &store).await;
    refused
        .carry(
            &off,
            &[],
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
        .share(team, bob.account(), Access::View, &identity)
        .await
        .unwrap();
    alice.transfer(team, bob.account()).await.unwrap();
    let payers = || -> Vec<String> {
        [team, note]
            .iter()
            .map(|block| {
                harness
                    .database()
                    .query_row(
                        "SELECT payer FROM blocks WHERE id = ?1",
                        [block.to_string()],
                        |row| row.get(0),
                    )
                    .unwrap()
            })
            .collect()
    };
    let [alices_own, bobs_own] = [&alice, &bob].map(|peer| peer.account().to_string());
    assert_eq!(payers(), [alices_own.clone(), alices_own]);
    // Again, as after a stop.
    for _ in 0..2 {
        bob.take_over(team, alice.account()).await.unwrap();
        assert_eq!(payers(), [bobs_own.clone(), bobs_own.clone()]);
        assert_eq!(bob.summary(note).await.unwrap().access, Access::Manage);
        for block in [team, note] {
            assert!(alice.open::<TextContent>(block).await.is_err());
        }
    }
    for unsent in refused.unsent() {
        let gone = refused.discard_unsent(unsent.block, unsent.refused);
        assert_eq!(gone.unwrap(), [(unsent.block, true)]);
        refused.replica_gone(unsent.block);
    }
    drop(refused);
    let device = harness.device(&bob, &bobs, &store).await;
    device
        .carry(
            &off,
            &[],
            &[(team, BlockParent::Root), (note, BlockParent::Block(team))],
        )
        .await
        .unwrap();
    // Alice's access went down with the workspace, so what waits is sealed under a new epoch, as
    // after any lowering (`Peer::reseal`).
    let drained = device.drain(|_| false).await.unwrap();
    let sent = device.resealed_as(device.local_head(note).unwrap());
    assert_eq!(sent, [ours]);
    assert_eq!(
        drained,
        [
            Drained::Resealed { block: note },
            Drained::Published {
                block: note,
                head: device.local_head(note).unwrap()
            }
        ]
    );
    assert_eq!(text(&bob, note).await, "one, and more");
    // The key both sides had is not taken for one made for the workspace Bob was refused.
    let key = off.keys().keys_of(note, KeyKind::Data)[0].id;
    let scope = device.keys().scope_key(team).unwrap();
    assert!(device.keys().wrap(key, scope).is_ok());

    harness.stop().await;
}

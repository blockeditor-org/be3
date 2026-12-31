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
    alices.carry(&local, team, BlockParent::Root).await.unwrap();
    alices
        .carry(&local, note, BlockParent::Block(team))
        .await
        .unwrap();
    alices.drain(|_| false).await.unwrap();
    let off = local_peer_with(Uuid::now_v7(), Uuid::now_v7(), &refs, &store);
    off.carry(&alices, team, BlockParent::Root).await.unwrap();
    off.carry(&alices, note, BlockParent::Block(team))
        .await
        .unwrap();
    let ours = saved_from(&off, note, Some(one), &["one, and more"]).await[0];

    // Not Bob's to have while it is Alice's.
    let refused = harness.device(&bob, &refs::RefsDb::memory(), &store).await;
    refused.carry(&off, team, BlockParent::Root).await.unwrap();
    refused
        .carry(&off, note, BlockParent::Block(team))
        .await
        .unwrap();
    assert_eq!(
        refused.drain(|_| false).await.unwrap(),
        [
            // Nothing of the workspace waited but that it is made, which Alice's is.
            Drained::Created { block: team },
            Drained::Unsent { block: note }
        ]
    );

    befriend(&alice, &bob).await;
    alice.refresh_keys(None).await.unwrap();
    let bobs = alice.verified_identity(bob.account()).unwrap();
    alice
        .share(team, bob.account(), Access::View, &bobs)
        .await
        .unwrap();
    alice.transfer(team, bob.account()).await.unwrap();
    bob.accept_ownership(team).await.unwrap();
    bob.refresh_keys(None).await.unwrap();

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
    // The space goes on counting against Alice's until Bob moves it to its place.
    assert_eq!(
        payers(),
        [alice.account().to_string(), alice.account().to_string()]
    );
    bob.set_parent(team, BlockParent::Root).await.unwrap();
    assert_eq!(
        payers(),
        [bob.account().to_string(), bob.account().to_string()]
    );

    // Alice keeps Edit on the workspace, and Manage on what she made in it, until Bob takes it.
    assert_eq!(alice.summary(team).await.unwrap().access, Access::Edit);
    assert_eq!(alice.summary(note).await.unwrap().access, Access::Manage);
    assert_eq!(bob.summary(note).await.unwrap().access, Access::Manage);
    let device = harness.device(&bob, &refs::RefsDb::memory(), &store).await;
    device.carry(&off, team, BlockParent::Root).await.unwrap();
    device
        .carry(&off, note, BlockParent::Block(team))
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
    assert_eq!(text(&alice, note).await, "one, and more");
    bob.grant(team, alice.account(), Access::None)
        .await
        .unwrap();
    assert!(alice.open::<TextContent>(note).await.is_err());

    harness.stop().await;
}

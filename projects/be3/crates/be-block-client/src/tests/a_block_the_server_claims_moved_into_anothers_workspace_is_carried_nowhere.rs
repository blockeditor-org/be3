use super::a_share_link_grants_view_to_an_account_no_one_granted::personal;
use super::*;

use be_type_text::TextContent;

/// What a local account made of a block goes to the server only with its keys, wrapped under the
/// scope the block lies in. A server claiming that this is a contact's workspace, whose key the
/// owner holds too, is not believed: the signed parent records place it elsewhere, so nothing goes.
#[tokio::test]
async fn a_block_the_server_claims_moved_into_anothers_workspace_is_carried_nowhere() {
    let mut harness = Harness::start().await;
    let owner = personal(&harness, "owner@example.com").await;
    let contact = personal(&harness, "contact@example.com").await;
    befriend(&owner, &contact).await;
    let theirs = workspace(&contact, "Theirs").await;
    let identity = contact.verified_identity(owner.account()).unwrap();
    contact
        .share(theirs, owner.account(), Access::Edit, &identity)
        .await
        .unwrap();
    let (refs, store) = (refs::RefsDb::memory(), MemoryStore::new());
    let local = local_peer_with(Uuid::now_v7(), Uuid::now_v7(), &refs, &store);
    let team = workspace(&local, "Private").await;
    let note = local
        .create::<TextContent>(BlockParent::Block(team))
        .await
        .unwrap();
    let one = saved(&local, note, &["one"]).await[0];
    let tree = [(team, BlockParent::Root), (note, BlockParent::Block(team))];
    let device = harness.device(&owner, &refs, &store).await;
    device.carry(&local, &[], &tree).await.unwrap();
    device.drain(|_| false).await.unwrap();
    // Made offline since, under keys the server has not seen.
    let under = local.keys().scope_key(team).unwrap();
    let (_, epoch) = local.keys().mint_data(note, under).unwrap();
    local.keys().record(&epoch);
    saved_from(&local, note, Some(one), &["one, and more"]).await;

    let held = || -> i64 {
        (harness.database())
            .query_row(
                "SELECT COUNT(*) FROM keys WHERE block_id = ?1",
                [note.to_string()],
                |row| row.get(0),
            )
            .unwrap()
    };
    let before = held();
    let moved = harness
        .database()
        .execute(
            "UPDATE blocks SET parent_kind = 2, parent_id = ?1 WHERE id = ?2",
            [theirs.to_string(), note.to_string()],
        )
        .unwrap();
    assert_eq!(moved, 1);
    harness.server.restart().await;
    harness.url = format!("ws://{}", harness.server.address);
    let device = harness
        .device(&owner, &refs::RefsDb::memory(), &store)
        .await;
    assert_eq!(device.summary(note).await.unwrap().scope, Some(theirs));
    let carried = device.carry(&local, &[], &tree).await;
    assert!(
        matches!(carried, Err(ClientError::Forged(block)) if block == note),
        "{carried:?}"
    );
    assert_eq!(device.pending(), refs::PendingCounts::default());
    let held = harness
        .database()
        .query_row(
            "SELECT COUNT(*) FROM keys WHERE block_id = ?1",
            [note.to_string()],
            |row| row.get::<_, i64>(0),
        )
        .unwrap();
    assert_eq!(held, before, "its keys went up");

    harness.stop().await;
}

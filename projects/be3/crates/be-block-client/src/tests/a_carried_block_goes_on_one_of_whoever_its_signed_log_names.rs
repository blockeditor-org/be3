use super::a_share_link_grants_view_to_an_account_no_one_granted::personal;
use super::*;

use be_block_protocol::BlockSummary;
use be_type_text::TextContent;

/// Someone who knows the id of a local note makes a block of it and lets this account edit it: it
/// is theirs, whatever the server says of who made it or of where it lies, and stays theirs while
/// it is carried.
#[tokio::test]
async fn a_carried_block_goes_on_one_of_whoever_its_signed_log_names() {
    let harness = Harness::start().await;
    let owner = personal(&harness, "owner@example.com").await;
    let bob = personal(&harness, "bob@example.com").await;
    befriend(&owner, &bob).await;
    let (refs, store) = (refs::RefsDb::memory(), MemoryStore::new());
    let local = local_peer_with(Uuid::now_v7(), Uuid::now_v7(), &refs, &store);
    let note = local
        .create::<TextContent>(BlockParent::Root)
        .await
        .unwrap();
    saved(&local, note, &["a secret"]).await;
    let metadata = Default::default();
    let (kind, root) = (TextContent::CONTENT_TYPE, BlockParent::Root);
    bob.create_block(note, kind, root, &metadata, false)
        .await
        .unwrap();
    let identity = bob.verified_identity(owner.account()).unwrap();
    bob.share(note, owner.account(), Access::Edit, &identity)
        .await
        .unwrap();

    let device = harness.device(&owner, &refs, &store).await;
    device.refresh_contacts().await.unwrap();
    let mine = workspace(&device, "Mine").await;
    let ours = local.summary(note).await.unwrap();
    let mut there = device.known_summaries(&[note]).await.unwrap().remove(0);
    device.learn(std::slice::from_ref(&there)).await.unwrap();
    there.author = Some(device.account());
    let brings = async |there: &BlockSummary| device.brings(&local, &ours, Some(there)).await;
    let brought = brings(&there).await.unwrap().unwrap();
    let owns = device.signed_onto(&there, false).await.unwrap();
    assert_eq!(owns, bob.account());

    let claimed = BlockSummary {
        parent: Some(BlockParent::Block(mine)),
        scope: Some(mine),
        ..there.clone()
    };
    let refused = brings(&claimed).await.map(|_| ());
    assert!(
        matches!(refused, Err(ClientError::Forged(block)) if block == note),
        "{refused:?}"
    );

    bob.transfer(note, owner.account()).await.unwrap();
    owner.accept_ownership(note).await.unwrap();
    let goes = [peer::carry::Goes::Brings(brought, root)];
    let carried = device.carry(&local, &goes).await;
    assert!(
        matches!(carried, Err(ClientError::Contended)),
        "{carried:?}"
    );
    assert_eq!(device.pending(), refs::PendingCounts::default());

    harness.stop().await;
}

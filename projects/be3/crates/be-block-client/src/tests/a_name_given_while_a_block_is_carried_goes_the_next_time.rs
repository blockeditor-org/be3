use super::a_share_link_grants_view_to_an_account_no_one_granted::personal;
use super::*;

/// A name given to a file after it was compared stays as it is, and goes the next time.
#[tokio::test]
async fn a_name_given_while_a_block_is_carried_goes_the_next_time() {
    let harness = Harness::start().await;
    let owner = personal(&harness, "owner@example.com").await;
    let (refs, store) = (refs::RefsDb::memory(), MemoryStore::new());
    let local = local_peer_with(Uuid::now_v7(), Uuid::now_v7(), &refs, &store);
    let list = workspace(&local, "List").await;
    let device = harness.device(&owner, &refs, &store).await;
    let of = [(list, BlockParent::Root)];
    carry(&local, &device, &of).await.unwrap();
    device.drain(|_| false).await.unwrap();
    let names = async |name: &str| {
        let named = |metadata: &mut be_block_content::BlockMetadata| {
            metadata.insert(&be_block_content::NAME, &name.to_owned());
        };
        local.define(list, named).await.unwrap();
    };
    names("Shopping").await;
    let ours = local.summary(list).await.unwrap();
    let there = device.known_summaries(&[list]).await.unwrap();
    let brings = device.brings(&local, &ours, Some(&there[0])).await;
    let brings = brings.unwrap().unwrap();
    names("Groceries").await;
    device
        .carry(
            &local,
            &[peer::carry::Goes::Brings(brings, BlockParent::Root)],
        )
        .await
        .unwrap();
    let name = |peer: &Peer<MemoryStore>, summary| peer.metadata(&summary).unwrap().name();
    let now = local.summary(list).await.unwrap();
    assert_eq!(name(&local, now).as_deref(), Some("Groceries"));
    device.drain(|_| false).await.unwrap();
    carry(&local, &device, &of).await.unwrap();
    device.drain(|_| false).await.unwrap();
    let there = device.known_summaries(&[list]).await.unwrap().remove(0);
    assert_eq!(name(&device, there).as_deref(), Some("Groceries"));

    harness.stop().await;
}

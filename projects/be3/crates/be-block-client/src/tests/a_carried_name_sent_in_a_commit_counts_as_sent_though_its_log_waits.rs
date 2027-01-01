use super::a_share_link_grants_view_to_an_account_no_one_granted::personal;
use super::*;

/// A name carried to a block given content meanwhile goes in a commit. What waits of the block's log
/// does not keep it from counting as sent, so one given there since stays.
#[tokio::test]
async fn a_carried_name_sent_in_a_commit_counts_as_sent_though_its_log_waits() {
    let harness = Harness::start().await;
    let owner = personal(&harness, "owner@example.com").await;
    let (refs, store) = (refs::RefsDb::memory(), MemoryStore::new());
    let (account, organization) = (Uuid::now_v7(), Uuid::now_v7());
    let open = || local_peer_with(account, organization, &refs, &store);
    let notes = Uuid::now_v7();
    let first = be_block_content::BlockMetadata::named("Notes");
    open()
        .create_block(
            notes,
            <TextContent as be_block_content::BlockContent>::CONTENT_TYPE,
            BlockParent::Root,
            &first,
            false,
        )
        .await
        .unwrap();
    let name = async |peer: &Peer<MemoryStore>, name: &str| {
        let named = |metadata: &mut be_block_content::BlockMetadata| {
            metadata.insert(&be_block_content::NAME, &name.to_owned());
        };
        peer.define(notes, named).await.unwrap();
    };
    let of = [(notes, BlockParent::Root)];
    let device = harness.device(&owner, &refs, &store).await;
    carry(&open(), &device, &of).await.unwrap();
    device.drain(|_| false).await.unwrap();

    name(&open(), "Notes A").await;
    open()
        .append(notes, "test", b"said", Default::default())
        .await
        .unwrap();
    carry(&open(), &device, &of).await.unwrap();
    assert_eq!(device.outbox_front(9).len(), 2, "the name and the log");

    let phone = harness.second(&owner).await;
    let named = async || {
        let there = phone.summary(notes).await.unwrap();
        phone.learn(std::slice::from_ref(&there)).await.unwrap();
        phone.metadata(&there).unwrap().name().unwrap()
    };
    phone
        .save(notes, &TextBlock::of("words"), None)
        .await
        .unwrap();
    let drained = device.drain(|_| false).await.unwrap();
    assert!(drained.contains(&Drained::Defined { block: notes }));
    assert_eq!(named().await, "Notes A");

    name(&phone, "Notes B").await;
    carry(&open(), &device, &of).await.unwrap();
    device.drain(|_| false).await.unwrap();
    assert_eq!(named().await, "Notes B");

    harness.stop().await;
}

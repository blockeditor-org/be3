use super::a_share_link_grants_view_to_an_account_no_one_granted::personal;
use super::*;

use be_type_text::TextContent;

/// What was written in a chat goes once, however often it is carried before the server has it.
#[tokio::test]
async fn a_log_carried_again_before_it_was_sent_is_there_once() {
    let harness = Harness::start().await;
    let owner = personal(&harness, "owner@example.com").await;
    let (refs, store) = (refs::RefsDb::memory(), MemoryStore::new());
    let local = local_peer_with(Uuid::now_v7(), Uuid::now_v7(), &refs, &store);
    let chat = local
        .create::<TextContent>(BlockParent::Root)
        .await
        .unwrap();
    let device = harness.device(&owner, &refs, &store).await;
    let says = async |said: &[u8]| {
        local
            .append(chat, "test", said, Default::default())
            .await
            .unwrap();
        carry(&local, &device, &[(chat, BlockParent::Root)])
            .await
            .unwrap();
    };
    says(b"one").await;
    says(b"two").await;
    device.drain(|_| false).await.unwrap();
    says(b"three").await;
    says(b"four").await;
    device.drain(|_| false).await.unwrap();
    assert_eq!(device.pending(), refs::PendingCounts::default());
    let phone = harness.second(&owner).await;
    let there = phone.read_log(chat, 0, u32::MAX).await.unwrap().entries;
    let said: Vec<_> = (there.iter())
        .map(|entry| entry.imported.as_ref().unwrap().id)
        .collect();
    let ours = local.read_log(chat, 0, u32::MAX).await.unwrap().entries;
    let ours: Vec<_> = ours.iter().map(|entry| entry.entry.id).collect();
    assert_eq!(said, ours);

    harness.stop().await;
}

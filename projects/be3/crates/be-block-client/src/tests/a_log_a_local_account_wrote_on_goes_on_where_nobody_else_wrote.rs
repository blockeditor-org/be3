use super::a_share_link_grants_view_to_an_account_no_one_granted::personal;
use super::*;

use be_type_text::TextContent;

/// What a local account wrote in a chat after it was carried follows what is there, still what its
/// author signed. Its entries name others by their places, so once another device wrote in it too
/// they have no place there, which is told.
#[tokio::test]
async fn a_log_a_local_account_wrote_on_goes_on_where_nobody_else_wrote() {
    let harness = Harness::start().await;
    let owner = personal(&harness, "owner@example.com").await;
    let (refs, store) = (refs::RefsDb::memory(), MemoryStore::new());
    let local = local_peer_with(Uuid::now_v7(), Uuid::now_v7(), &refs, &store);
    let chat = local
        .create::<TextContent>(BlockParent::Root)
        .await
        .unwrap();
    let device = harness.device(&owner, &refs, &store).await;
    let phone = harness.second(&owner).await;
    for said in [&b"hello"[..], b"again"] {
        local
            .append(chat, "test", said, Default::default())
            .await
            .unwrap();
        carry(&local, &device, &[(chat, BlockParent::Root)])
            .await
            .unwrap();
        device.drain(|_| false).await.unwrap();
        assert_eq!(device.pending(), refs::PendingCounts::default());
        let there = phone.read_log(chat, 0, u32::MAX).await.unwrap().entries;
        let ours = local.read_log(chat, 0, u32::MAX).await.unwrap().entries;
        assert_eq!(there.len(), ours.len());
        for (there, ours) in there.iter().zip(&ours) {
            let imported = there.imported.as_ref().unwrap();
            assert_eq!(imported.said, ours.opened);
            // As history is to be, to verify (`Peer::verify_imported`).
            let (place, count, _) = there.imported_at.unwrap();
            assert!(place == there.entry.seq && place < count);
            assert_eq!(there.entry.author, owner.account());
        }
    }

    for peer in [&phone, &local] {
        peer.append(chat, "test", b"more", Default::default())
            .await
            .unwrap();
    }
    let carried = carry(&local, &device, &[(chat, BlockParent::Root)]).await;
    assert!(
        matches!(carried, Err(ClientError::Contended)),
        "{carried:?}"
    );

    harness.stop().await;
}

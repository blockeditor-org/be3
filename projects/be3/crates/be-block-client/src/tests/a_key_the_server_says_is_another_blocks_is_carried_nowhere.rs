use super::a_share_link_grants_view_to_an_account_no_one_granted::personal;
use super::*;

use be_type_text::TextContent;

/// A server that names another block as the one a carried block's key is of would have it wrapped
/// for whoever reads that one: nothing of the block goes, and the key is not held as that block's.
/// Its epochs are the server's word too: the last there can be ends none.
#[tokio::test]
async fn a_key_the_server_says_is_another_blocks_is_carried_nowhere() {
    let harness = Harness::start().await;
    let owner = personal(&harness, "owner@example.com").await;
    let (refs, store) = (refs::RefsDb::memory(), MemoryStore::new());
    let local = local_peer_with(Uuid::now_v7(), Uuid::now_v7(), &refs, &store);
    let note = local
        .create::<TextContent>(BlockParent::Root)
        .await
        .unwrap();
    saved(&local, note, &["one"]).await;
    let device = harness.device(&owner, &refs, &store).await;
    let theirs = device
        .create::<TextContent>(BlockParent::Root)
        .await
        .unwrap();
    let key = local.keys().keys_of(note, KeyKind::Data)[0].id;
    let says = |id, block| KeySet {
        keys: vec![KeyRow {
            id,
            block,
            kind: KeyKind::Data,
            epoch: u64::MAX,
        }],
        wrapped: Vec::new(),
    };
    device.keys().absorb(says(key, theirs));
    let carried = carry(&local, &device, &[(note, BlockParent::Root)]).await;
    assert!(
        matches!(
            carried,
            Err(ClientError::Store(be_block_store::StoreError::Corrupt))
        ),
        "{carried:?}"
    );
    assert_eq!(device.pending(), refs::PendingCounts::default());
    assert!(!device.keys().trusted(key) && device.keys().block_of(key).is_none());

    device.keys().absorb(says(Uuid::new_v4(), note));
    carry(&local, &device, &[(note, BlockParent::Root)])
        .await
        .unwrap();

    harness.stop().await;
}

use super::a_share_link_grants_view_to_an_account_no_one_granted::personal;
use super::*;

/// What an account keeps of one whose files came to it may be of a newer build: an attach by this
/// one writes nothing over what it does not read.
#[tokio::test]
async fn a_former_account_a_newer_build_kept_is_left_as_it_is() {
    let harness = Harness::start().await;
    let owner = personal(&harness, "owner@example.com").await;
    let (refs, store) = (refs::RefsDb::memory(), MemoryStore::new());
    let local = local_peer_with(Uuid::now_v7(), Uuid::now_v7(), &refs, &store);
    let device = harness.device(&owner, &refs, &store).await;
    let connection = device.connection();
    let records = async || {
        AccountRecords::open(&connection, device.account(), device.keys().identity())
            .await
            .unwrap()
            .expect("the account has a block")
    };
    let newer = b"of a newer build".to_vec();
    let former = local.account();
    let kept = be_block::AccountBlock::set_former(former, Some(newer.clone()));
    (records().await)
        .update(|_| crate::peer::account_block::answered(vec![kept.clone()]))
        .await
        .unwrap();

    (device.keep_former(&local, "Laptop", &[Uuid::now_v7()]))
        .await
        .unwrap();
    let held = std::sync::Mutex::new(None);
    (records().await)
        .update(|content| {
            *held.lock().unwrap() = content.root().former.get(&former).cloned();
            crate::peer::account_block::answered(Vec::new())
        })
        .await
        .unwrap();
    assert_eq!(held.into_inner().unwrap(), Some(newer));
    assert_eq!(device.former_accounts(), []);
    harness.stop().await;
}

use super::a_share_link_grants_view_to_an_account_no_one_granted::personal;
use super::*;

/// The owner writes under the key made by someone a share link let in, who is no one's contact,
/// and a device new to the block, which a contact and that stranger each sealed a key, opens both
/// as it first reads them.
#[tokio::test]
async fn the_owner_writes_under_a_key_a_share_links_opener_made() {
    let harness = Harness::start().await;
    let owner = personal(&harness, "owner@example.com").await;
    let contact = personal(&harness, "contact@example.com").await;
    let opener = personal(&harness, "opener@example.com").await;
    befriend(&owner, &contact).await;
    let block = workspace(&owner, "Plans").await;
    let identity = owner.verified_identity(contact.account()).unwrap();
    owner
        .share(block, contact.account(), Access::Edit, &identity)
        .await
        .unwrap();
    let link = owner
        .make_share_link(block, Access::Edit, Admits::Members)
        .await
        .unwrap();
    crate::share_links::open_share_link(
        &opener.connection(),
        opener.keys().identity(),
        opener.account(),
        &link,
        None,
    )
    .await
    .unwrap();
    relayed(&owner, block).await.unwrap();
    relayed(&opener, block).await.unwrap();

    makes_the_next_key(&owner, (contact.account(), &identity), &opener, block).await;
    relayed(&owner, block).await.unwrap();

    assert!(!contact.keys().holds_log(block), "new to the block");
    contact.refresh_keys(None).await.unwrap();
    let key = contact.summary(block).await.unwrap().key.unwrap();
    assert!(contact.keys().trusted(key), "opened as it was first read");

    harness.stop().await;
}

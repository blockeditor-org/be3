use super::a_share_link_grants_view_to_an_account_no_one_granted::personal;
use super::*;

/// No commit holds the name of a block that has no content. One a local account gave it since it
/// was carried goes to the server, and an older one takes nothing back there.
#[tokio::test]
async fn a_new_name_of_a_block_without_content_is_carried() {
    let harness = Harness::start().await;
    let owner = personal(&harness, "owner@example.com").await;
    let (refs, store) = (refs::RefsDb::memory(), MemoryStore::new());
    let (account, organization) = (Uuid::now_v7(), Uuid::now_v7());
    let open = || local_peer_with(account, organization, &refs, &store);
    let local = open();
    let team = workspace(&local, "Team").await;
    let name = async |peer: &Peer<MemoryStore>, name: &str| {
        let named = |metadata: &mut be_block_content::BlockMetadata| {
            metadata.insert(&be_block_content::NAME, &name.to_owned());
        };
        peer.define(team, named).await.unwrap();
    };
    let device = harness.device(&owner, &refs, &store).await;
    let phone = harness.second(&owner).await;
    let named = async || {
        carry(&open(), &device, &[(team, BlockParent::Root)])
            .await
            .unwrap();
        device.drain(|_| false).await.unwrap();
        let there = phone.summary(team).await.unwrap();
        phone.learn(std::slice::from_ref(&there)).await.unwrap();
        phone.metadata(&there).unwrap().name().unwrap()
    };
    assert_eq!(named().await, "Team");
    name(&local, "Team A").await;
    assert_eq!(named().await, "Team A");
    name(&phone, "Team B").await;
    assert_eq!(named().await, "Team B");

    harness.stop().await;
}

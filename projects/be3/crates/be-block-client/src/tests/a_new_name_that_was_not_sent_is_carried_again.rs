use super::a_share_link_grants_view_to_an_account_no_one_granted::personal;
use super::*;

/// A new name counts as carried once the server has it: what waited goes as the device signs out of
/// the account, so the next time it goes again.
#[tokio::test]
async fn a_new_name_that_was_not_sent_is_carried_again() {
    let harness = Harness::start().await;
    let owner = personal(&harness, "owner@example.com").await;
    let (refs, store) = (refs::RefsDb::memory(), MemoryStore::new());
    let (account, organization) = (Uuid::now_v7(), Uuid::now_v7());
    let open = || local_peer_with(account, organization, &refs, &store);
    let team = workspace(&open(), "Team").await;
    let name = async |peer: &Peer<MemoryStore>, name: &str| {
        let named = |metadata: &mut be_block_content::BlockMetadata| {
            metadata.insert(&be_block_content::NAME, &name.to_owned());
        };
        peer.define(team, named).await.unwrap();
    };
    let of = [(team, BlockParent::Root)];
    let device = harness.device(&owner, &refs, &store).await;
    carry(&open(), &device, &of).await.unwrap();
    device.drain(|_| false).await.unwrap();
    name(&open(), "Team A").await;
    carry(&open(), &device, &of).await.unwrap();
    // Compared again while it waits, nothing is new.
    carry(&open(), &device, &of).await.unwrap();
    assert_eq!(device.outbox_front(9).len(), 1);
    drop(device);
    refs.forget(&harness.url, owner.account(), owner.organization())
        .unwrap();

    let device = harness.device(&owner, &refs, &store).await;
    assert_eq!(device.outbox_front(9).len(), 0);
    carry(&open(), &device, &of).await.unwrap();
    device.drain(|_| false).await.unwrap();
    let phone = harness.second(&owner).await;
    let named = async || {
        let there = phone.summary(team).await.unwrap();
        phone.learn(std::slice::from_ref(&there)).await.unwrap();
        phone.metadata(&there).unwrap().name().unwrap()
    };
    assert_eq!(named().await, "Team A");

    // The server has it now: one given there since stays.
    name(&phone, "Team B").await;
    carry(&open(), &device, &of).await.unwrap();
    device.drain(|_| false).await.unwrap();
    assert_eq!(named().await, "Team B");

    harness.stop().await;
}

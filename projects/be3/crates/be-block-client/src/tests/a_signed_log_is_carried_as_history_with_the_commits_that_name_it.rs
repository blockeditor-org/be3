use super::a_share_link_grants_view_to_an_account_no_one_granted::personal;
use super::*;

use be_type_text::TextContent;

/// The entries of a block's log were signed for the organization it was in. Carried to another they
/// are its history there, still what their author signed, and the commits made on that log go too,
/// whose heads of it (`Commit::log_through`) the server never had.
#[tokio::test]
async fn a_signed_log_is_carried_as_history_with_the_commits_that_name_it() {
    let harness = Harness::start().await;
    let owner = personal(&harness, "owner@example.com").await;
    let (refs, store) = (refs::RefsDb::memory(), MemoryStore::new());
    let local = local_peer_with(Uuid::now_v7(), Uuid::now_v7(), &refs, &store);
    let team = workspace(&local, "Team").await;
    let chat = local
        .create::<TextContent>(BlockParent::Block(team))
        .await
        .unwrap();
    for said in [&b"hello"[..], b"again"] {
        local
            .append(chat, "test", said, Default::default())
            .await
            .unwrap();
    }
    let one = saved(&local, chat, &["one"]).await[0];
    assert!(local.commits().get(one).unwrap().log_through.is_some());
    let device = harness.device(&owner, &refs, &store).await;
    device
        .carry(
            &local,
            &[],
            &[(team, BlockParent::Root), (chat, BlockParent::Block(team))],
        )
        .await
        .unwrap();
    device.drain(|_| false).await.unwrap();
    assert_eq!(device.pending(), refs::PendingCounts::default());

    let phone = harness.second(&owner).await;
    assert_eq!(phone.summary(chat).await.unwrap().head, Some(one));
    assert_eq!(text(&phone, chat).await, "one");
    let there = phone.export_log(chat).await.unwrap();
    assert_eq!(there, local.export_log(chat).await.unwrap());
    assert_eq!(there.len(), 2);
    assert!(there.iter().all(|entry| entry.author == local.account()));

    harness.stop().await;
}

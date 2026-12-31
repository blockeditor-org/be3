use super::a_share_link_grants_view_to_an_account_no_one_granted::personal;
use super::*;

use be_type_text::TextContent;

/// A repository holds the commits of its versions, which no commit of its own names: they go with
/// it, the first time and those made since.
#[tokio::test]
async fn what_a_local_block_holds_for_good_is_held_on_the_server() {
    let harness = Harness::start().await;
    let owner = personal(&harness, "owner@example.com").await;
    let (refs, store) = (refs::RefsDb::memory(), MemoryStore::new());
    let local = local_peer_with(Uuid::now_v7(), Uuid::now_v7(), &refs, &store);
    let note = local
        .create::<TextContent>(BlockParent::Root)
        .await
        .unwrap();
    let mut head = saved(&local, note, &["one"]).await[0];
    let device = harness.device(&owner, &refs, &store).await;
    let mut held = Vec::new();
    for word in ["two", "three"] {
        let mut version = local.commits().get(head).unwrap();
        version.time += 1;
        let key = local.sealing_key(note).await.unwrap();
        let version = local.commits().put(key, &version).unwrap().hash();
        local
            .hold(note, &[version], be_block_protocol::Hold::Lasting)
            .await
            .unwrap();
        held.push(version);
        head = saved_from(&local, note, Some(head), &[word]).await[0];
        carry(&local, &device, &[(note, BlockParent::Root)])
            .await
            .unwrap();
        device.drain(|_| false).await.unwrap();
        let phone = harness.second(&owner).await;
        assert_eq!(text(&phone, note).await, word);
        for version in &held {
            assert!(phone.try_fetch(*version).await.unwrap(), "after {word}");
        }
    }

    harness.stop().await;
}

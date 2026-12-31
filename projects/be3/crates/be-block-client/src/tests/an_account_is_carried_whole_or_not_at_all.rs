use super::a_share_link_grants_view_to_an_account_no_one_granted::personal;
use super::*;

use be_type_text::TextContent;

/// Blocks carried together wait in the outbox from one write on. Where that write is refused, or
/// one of them can not go (a key of it that this device can not place), nothing of any does, and it
/// can be done again at once.
#[tokio::test]
async fn an_account_is_carried_whole_or_not_at_all() {
    let harness = Harness::start().await;
    let owner = personal(&harness, "owner@example.com").await;
    let store = MemoryStore::new();
    let local = local_peer_on(&store);
    let team = workspace(&local, "Team").await;
    let mut tree = vec![(team, BlockParent::Root)];
    for word in ["one", "two"] {
        let note = local
            .create::<TextContent>(BlockParent::Block(team))
            .await
            .unwrap();
        saved(&local, note, &[word]).await;
        tree.push((note, BlockParent::Block(team)));
    }
    let refs = refs::RefsDb::memory();
    let device = harness.device(&owner, &refs, &store).await;
    refs.refuse(refs::Table::Outbox, true);
    assert!(device.carry(&local, &[], &tree).await.is_err());
    refs.refuse(refs::Table::Outbox, false);
    assert_eq!(device.pending(), refs::PendingCounts::default());

    let odd = local
        .create::<TextContent>(BlockParent::Block(team))
        .await
        .unwrap();
    local.keys().record(&KeySet {
        keys: vec![KeyRow {
            id: Uuid::new_v4(),
            block: odd,
            kind: KeyKind::Data,
            epoch: 2,
        }],
        wrapped: Vec::new(),
    });
    let with_odd = [&tree[..], &[(odd, BlockParent::Block(team))]].concat();
    let carried = device.carry(&local, &[], &with_odd).await;
    assert!(
        matches!(carried, Err(ClientError::Locked(block)) if block == odd),
        "{carried:?}"
    );
    assert_eq!(device.pending(), refs::PendingCounts::default());

    device.carry(&local, &[], &tree).await.unwrap();
    device.drain(|_| false).await.unwrap();
    assert_eq!(device.pending(), refs::PendingCounts::default());
    let phone = harness.second(&owner).await;
    assert_eq!(text(&phone, tree[1].0).await, "one");
    assert_eq!(text(&phone, tree[2].0).await, "two");

    harness.stop().await;
}

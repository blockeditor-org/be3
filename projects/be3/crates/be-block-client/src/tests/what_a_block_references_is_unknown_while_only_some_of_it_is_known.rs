use super::*;

/// A device that read a block's content and doesn't know all it references doesn't take what it
/// knows for all there is: what it keeps of the listing is unknown until the server listed it.
/// Offline it lists what it knows.
#[tokio::test]
async fn what_a_block_references_is_unknown_while_only_some_of_it_is_known() {
    let harness = Harness::start().await;
    let refs = refs::RefsDb::memory();
    let store = MemoryStore::new();
    let owner = harness.owner("owner@example.com").await;
    let (first, second) = (note(&owner).await, note(&owner).await);
    let mut linking = Vec::new();
    for targets in [vec![first, second], Vec::new()] {
        let link = owner.create::<Link>(BlockParent::Root).await.unwrap();
        owner.save(link, &Link { targets }, None).await.unwrap();
        linking.push(link);
    }
    let links = Listing::References(linking[0]);
    let device = harness.device(&owner, &refs, &store).await;
    for link in &linking {
        device.summary(*link).await.unwrap();
        device.open::<Link>(*link).await.unwrap();
    }
    device.summary(first).await.unwrap();
    assert!(device.kept_listing(links).await.is_none());
    let empty = device.kept_listing(Listing::References(linking[1])).await;
    assert!(empty.expect("it references nothing").blocks.is_empty());
    drop(device);

    let device = harness.offline(&owner, &refs, &store);
    let ids = |listed: &[be_block_protocol::BlockSummary]| -> Vec<Uuid> {
        listed.iter().map(|summary| summary.id).collect()
    };
    assert_eq!(ids(&device.listing(links).await.unwrap().blocks), [first]);

    harness.reconnect(&device, owner.token()).await;
    let listed = device.listing(links).await.unwrap().blocks;
    assert_eq!(listed.len(), 2);
    let kept = device.kept_listing(links).await.expect("it was listed");
    assert_eq!(ids(&kept.blocks), ids(&listed));
}

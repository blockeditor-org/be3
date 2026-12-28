use be_type_workspace::FolderContent;

use super::*;

/// Settings a device makes at a root it has yet to list are not taken for all there is at it, by
/// which the host would make others anew: what it keeps of the root is unknown until the server
/// lists it. A folder made here holds what is made in it here, and that is known.
#[tokio::test]
async fn what_is_made_where_this_device_never_listed_leaves_the_listing_unknown() {
    let ids = |blocks: &[be_block_protocol::BlockSummary]| -> Vec<Uuid> {
        blocks.iter().map(|summary| summary.id).collect()
    };
    let roots = Listing::Children(BlockParent::Root);
    let harness = Harness::start().await;
    let refs = refs::RefsDb::memory();
    let store = MemoryStore::new();
    let owner = harness.owner("owner@example.com").await;
    let theirs = workspace(&owner, "Theirs").await;
    drop(harness.device(&owner, &refs, &store).await);

    let device = harness.offline(&owner, &refs, &store);
    let folder = device
        .create::<FolderContent>(BlockParent::Root)
        .await
        .unwrap();
    let child = device
        .create::<FolderContent>(BlockParent::Block(folder))
        .await
        .unwrap();
    assert!(device.kept_listing(roots).await.is_none());
    let within = device
        .kept_listing(Listing::Children(BlockParent::Block(folder)))
        .await
        .expect("what a folder made here holds is known");
    assert_eq!(ids(&within.blocks), [child]);

    harness.reconnect(&device, owner.token()).await;
    let listed = device.listing(roots).await.unwrap().blocks;
    assert!(ids(&listed).contains(&theirs) && ids(&listed).contains(&folder));
    let kept = device.kept_listing(roots).await.expect("it was listed");
    assert_eq!(kept.blocks.len(), listed.len());
}

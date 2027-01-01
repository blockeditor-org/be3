use super::*;
use be_block_protocol::Listing;
use be_type_workspace::{Folder, FolderContent};

async fn folder(peer: &Peer<MemoryStore>, name: &str, parent: BlockParent) -> Uuid {
    let metadata = be_block_content::BlockMetadata::named(name);
    let kind = FolderContent::CONTENT_TYPE;
    let made = peer.create_block(Uuid::now_v7(), kind, parent, &metadata, false);
    made.await.unwrap().id
}

async fn names(peer: &Peer<MemoryStore>, folder: Uuid, named: &[Uuid]) {
    let mut content = FolderContent::default();
    for block in named {
        content.apply(&Folder::default().add(*block));
    }
    let head = peer.local_head(folder);
    peer.save(folder, &content, head).await.unwrap();
}

async fn deleted(peer: &Peer<MemoryStore>) -> Vec<Uuid> {
    let listed = peer.listing(Listing::Deleted).await.unwrap().blocks;
    listed.iter().map(|block| block.id).collect()
}

/// A deleted block keeps its parent, whose content names it no more: a device lists it where it
/// was deleted online, where it was deleted offline, and for an account of no server, also once
/// it starts again. One its folder has yet to name is none.
#[tokio::test]
async fn a_block_its_folder_names_no_more_is_deleted_with_no_server() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let (refs, store) = (refs::RefsDb::memory(), MemoryStore::new());
    let laptop = harness.device(&owner, &refs, &store).await;
    let plans = folder(&laptop, "Plans", BlockParent::Root).await;
    let inside = BlockParent::Block(plans);
    let old = folder(&laptop, "Old", inside).await;
    let kept = folder(&laptop, "Kept", inside).await;
    names(&laptop, plans, &[old, kept]).await;
    names(&laptop, plans, &[kept]).await;
    assert_eq!(deleted(&laptop).await, [old]);
    drop(laptop);

    let offline = harness.offline(&owner, &refs, &store);
    assert_eq!(deleted(&offline).await, [old]);
    let new = folder(&offline, "New", inside).await;
    assert_eq!(deleted(&offline).await, [old], "not named yet");
    names(&offline, plans, &[new]).await;
    assert_eq!(deleted(&offline).await, [old, kept]);
    drop(offline);
    let again = harness.offline(&owner, &refs, &store);
    assert_eq!(deleted(&again).await, [old, kept]);

    let (account, organization) = (Uuid::now_v7(), Uuid::now_v7());
    let (refs, store) = (refs::RefsDb::memory(), MemoryStore::new());
    let local = || {
        let config = PeerConfig::new("", identity("local@example.com"), Credentials::Header);
        Peer::local(
            config.refs(refs.clone()),
            account,
            organization,
            store.clone(),
        )
        .unwrap()
    };
    let alone = local();
    let plans = folder(&alone, "Plans", BlockParent::Root).await;
    let old = folder(&alone, "Old", BlockParent::Block(plans)).await;
    assert!(deleted(&alone).await.is_empty(), "not named yet");
    names(&alone, plans, &[old]).await;
    assert!(deleted(&alone).await.is_empty());
    names(&alone, plans, &[]).await;
    assert_eq!(deleted(&alone).await, [old]);
    drop(alone);
    assert_eq!(deleted(&local()).await, [old]);
}

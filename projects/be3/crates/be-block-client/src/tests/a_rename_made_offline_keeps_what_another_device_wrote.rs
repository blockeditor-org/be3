use super::*;

use be_block_content::NAME;
use be_type_text::{TextBlock, TextContent};

/// This device wrote the note, then heard of another's newer version and read it: a rename kept
/// for the outbox goes on that.
#[tokio::test]
async fn a_rename_made_offline_keeps_what_another_device_wrote() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let refs = refs::RefsDb::memory();
    let store = MemoryStore::new();
    let laptop = harness.device(&owner, &refs, &store).await;
    let note = laptop
        .create::<TextContent>(BlockParent::Root)
        .await
        .unwrap();
    let ours = TextBlock::of("ours");
    let ours = laptop.save(note, &ours, None).await.unwrap().published();
    let theirs = TextBlock::of("theirs");
    let theirs = owner.save(note, &theirs, ours).await.unwrap().published();
    laptop.heard_head(note, theirs.unwrap()).unwrap();
    let commit = laptop.load_head(note, theirs.unwrap()).await.unwrap();
    laptop.read_manifest(&commit.manifest).await.unwrap();
    drop(laptop);

    let offline = harness.offline(&owner, &refs, &store);
    offline
        .keep_definition(note, |metadata| metadata.insert(&NAME, &"New".to_owned()))
        .await
        .unwrap();
    let head = offline.held_head(note).unwrap();
    let commit = offline.load_head(note, head).await.unwrap();
    assert_eq!(commit.parents, Vec::from_iter(theirs));
    let text = offline.open::<TextContent>(note).await.unwrap().unwrap();
    assert_eq!(TextBlock::text(&text), "theirs");

    harness.stop().await;
}

use super::*;

use be_type_text::{TextBlock, TextContent};

#[tokio::test]
async fn a_device_that_starts_offline_reads_what_another_wrote_over_its_own() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let path = harness.server.directory.join("device").join("refs.sqlite3");
    let store = MemoryStore::new();
    let (note, ours, theirs) = {
        let refs = refs::RefsDb::open(&path).unwrap();
        let laptop = harness.device(&owner, &refs, &store).await;
        let note = laptop
            .create::<TextContent>(BlockParent::Root)
            .await
            .unwrap();
        let content = TextBlock::of("ours");
        let ours = laptop
            .save(note, &content, None)
            .await
            .unwrap()
            .published()
            .unwrap();
        let content = TextBlock::of("theirs");
        let theirs = owner
            .save(note, &content, Some(ours))
            .await
            .unwrap()
            .published()
            .unwrap();
        // As its session tells it, with the block open.
        laptop.heard_head(note, theirs).unwrap();
        let commit = laptop.load_head(note, theirs).await.unwrap();
        laptop.read_manifest(&commit.manifest).await.unwrap();
        laptop.write_waiting().unwrap();
        (note, ours, theirs)
    };

    let refs = refs::RefsDb::open(&path).unwrap();
    let offline = harness.offline(&owner, &refs, &store);
    assert_eq!(offline.local_head(note), Some(ours));
    assert_eq!(offline.held_head(note), Some(theirs));

    let content = TextBlock::of("ours again");
    offline.save(note, &content, Some(theirs)).await.unwrap();
    let waiting = offline.held_head(note);
    assert_eq!(waiting, offline.local_head(note));
    assert_ne!(waiting, Some(theirs), "its own waits to be sent");

    harness.stop().await;
}

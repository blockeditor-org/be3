use be_block_content::Part;
use be_block_store::ObjectStore;
use be_type_text::TextContent;

use super::*;

/// A part a writer finished, its `Written` dropped, that only a commit stashed offline reuses
/// (a merge's unsaved side, which no ref names until the merge seals): the stash is kept for the
/// outbox to send and hold, so a collection leaves its objects and the stash reads back whole.
#[tokio::test]
async fn a_part_only_a_stash_made_offline_names_survives_a_collection() {
    let harness = Harness::start().await;
    let owner = harness.owner("writer@example.com").await;
    let refs = refs::RefsDb::memory();
    let store = MemoryStore::new();
    let laptop = harness.device(&owner, &refs, &store).await;
    let folder = workspace(&laptop, "Parts").await;
    let block = laptop
        .create::<TextContent>(BlockParent::Block(folder))
        .await
        .unwrap();
    let head = laptop.newest_head(block).await.unwrap();
    let bytes = pseudorandom(16 * 1024, 11);
    let mut writer = laptop.part_writer(block).await.unwrap();
    writer.write(&bytes).unwrap();
    let part = writer.finish().unwrap().part().expect("bytes were written");
    let objects = laptop.part_objects(&[part]).unwrap();
    drop(laptop);

    let offline = harness.offline(&owner, &refs, &store);
    assert_eq!(offline.commits().vault().unnamed_count(), objects.len());
    let stashed = offline
        .stash(
            block,
            Write::encoded(
                TextContent::CONTENT_TYPE,
                Part::node(vec![Part::from(b"unsaved".as_slice()), Part::Reused(part)]),
                head,
            ),
        )
        .await
        .unwrap();

    assert_eq!(
        offline.collect_unnamed(&Default::default()).unwrap(),
        0,
        "a collection removed what the stash names"
    );
    let commit = offline.commits().get(stashed).unwrap();
    for object in offline.commits().vault().objects(&commit.manifest).unwrap() {
        assert!(store.has(object).unwrap(), "the stash's {object} went");
    }
    assert_eq!(
        offline
            .commits()
            .vault()
            .read_part(part, 0, part.length())
            .unwrap(),
        bytes
    );

    harness.reconnect(&offline, owner.token()).await;
    offline.drain(|_| false).await.unwrap();
    assert_eq!(offline.pending().operations, 0);
    assert!(
        offline.unsent().is_empty(),
        "the stash's hold was not sent once connected"
    );
    harness.stop().await;
}

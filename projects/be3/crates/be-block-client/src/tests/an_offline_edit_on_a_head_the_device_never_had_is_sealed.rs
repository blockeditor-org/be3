use super::*;

use be_block_content::NAME;
use be_block_store::{FileStore, ObjectStore};
use be_type_text::{TextBlock, TextContent};

/// A device heard of a head as its connection went, and never had the commit, nor that it
/// renamed the block. What it edits on it is sealed once it is back, though the server has let
/// that commit go meanwhile, and the merge with the server's head keeps the name.
#[tokio::test]
async fn an_offline_edit_on_a_head_the_device_never_had_is_sealed() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let phone = harness.second(&owner).await;
    let refs = refs::RefsDb::memory();
    let store = MemoryStore::new();
    let laptop = harness.device(&owner, &refs, &store).await;
    let team = workspace(&laptop, "Team").await;
    let note = laptop
        .create::<TextContent>(BlockParent::Block(team))
        .await
        .unwrap();
    saved(&laptop, note, &["one"]).await;
    laptop
        .define(note, |metadata| metadata.insert(&NAME, &"Old".to_owned()))
        .await
        .unwrap();
    drop(laptop);

    let renamed = phone
        .define(note, |metadata| metadata.insert(&NAME, &"New".to_owned()))
        .await
        .unwrap()
        .head
        .unwrap();
    let theirs = saved_from(&phone, note, Some(renamed), &["phone\none"]).await[0];
    let objects = FileStore::open(harness.server.directory.join("objects")).unwrap();
    objects.remove(renamed.hash()).unwrap();

    let offline = harness.offline(&owner, &refs, &store);
    harness.reconnect(&offline, owner.token()).await;
    let edit = TextBlock::of("one\nlaptop");
    let write = Write::encoded(TextContent::CONTENT_TYPE, edit.parts(), Some(renamed));
    let Sealed::Sealed(ours) = offline.seal(note, write).await.unwrap() else {
        panic!("the edit is sealed");
    };
    assert_eq!(
        offline.drain(|_| false).await.unwrap(),
        vec![Drained::Diverged {
            block: note,
            local: ours,
            remote: Some(theirs),
        }]
    );
    let merged = TextBlock::of("phone\none\nlaptop");
    let write =
        Write::encoded(TextContent::CONTENT_TYPE, merged.parts(), Some(theirs)).merging(None, ours);
    let Saved::Published(head) = offline.write(note, write).await.unwrap() else {
        panic!("the merge is published");
    };
    let name = phone.metadata_of(note, head).await.unwrap().name();
    assert_eq!(name.as_deref(), Some("New"));

    harness.stop().await;
}

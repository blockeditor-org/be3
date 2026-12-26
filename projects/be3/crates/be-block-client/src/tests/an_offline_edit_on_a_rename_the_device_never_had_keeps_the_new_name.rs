use super::*;

use be_block_content::NAME;
use be_type_text::{TextBlock, TextContent};

/// A device heard of a head as its connection went, and never had the commit, nor that it
/// renamed the block. That head is still the newest when the device is back, so the server
/// takes an edit made on it with no merge: the edit is not sealed under the name the device
/// last heard, but once it can ask what the head's is.
#[tokio::test]
async fn an_offline_edit_on_a_rename_the_device_never_had_keeps_the_new_name() {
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

    let offline = harness.offline(&owner, &refs, &store);
    let edit = TextBlock::of("one\nlaptop");
    let write = || Write::encoded(TextContent::CONTENT_TYPE, edit.parts(), Some(renamed));
    let guessed = offline.seal(note, write()).await;
    assert!(
        guessed.as_ref().is_err_and(ClientError::is_unreachable),
        "{guessed:?}"
    );
    harness.reconnect(&offline, owner.token()).await;
    let Sealed::Sealed(_) = offline.seal(note, write()).await.unwrap() else {
        panic!("the edit is sealed");
    };
    offline.drain(|_| false).await.unwrap();
    let summary = phone.summary(note).await.unwrap();
    assert_ne!(summary.head, Some(renamed), "the edit is published");
    let name = phone.metadata_of_summary(&summary).await.unwrap().name();
    assert_eq!(name.as_deref(), Some("New"));

    harness.stop().await;
}

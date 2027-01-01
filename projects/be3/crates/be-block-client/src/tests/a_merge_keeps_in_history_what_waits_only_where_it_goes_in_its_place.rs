use super::*;

use be_type_text::{TextBlock, TextContent};

/// Offline, a restore keeps what it replaced beside it. A merge on top of it is sent after it; one
/// with what another device wrote is sent in its place, and is kept with both.
#[tokio::test]
async fn a_merge_keeps_in_history_what_waits_only_where_it_goes_in_its_place() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let phone = harness.second(&owner).await;
    let refs = refs::RefsDb::memory();
    let store = MemoryStore::new();
    let laptop = harness.device(&owner, &refs, &store).await;
    let note = laptop
        .create::<TextContent>(BlockParent::Root)
        .await
        .unwrap();
    let first = TextBlock::of("first");
    let first = laptop.save(note, &first, None).await.unwrap().published();
    drop(laptop);
    let theirs = TextBlock::of("theirs");
    let theirs = phone.save(note, &theirs, first).await.unwrap().published();

    let offline = harness.offline(&owner, &refs, &store);
    let sealed = async |text: &str, on, merging: (_, _)| {
        let content = TextBlock::of(text);
        let write = offline.content_write(&content, on);
        let write = offline
            .seal(note, write.merging(merging.0, merging.1))
            .await;
        let Sealed::Sealed(commit) = write.unwrap() else {
            panic!("the text changed");
        };
        let waiting = offline.pending_history(note).into_iter();
        let mut made = waiting.filter(|entry| entry.commit == commit);
        let made = made.next().expect("it waits");
        (commit, made.parents, made.pinned)
    };
    let replaced = async |text: &str| {
        let content = TextBlock::of(text);
        let write = offline.content_write(&content, first);
        offline.stash(note, write).await.unwrap()
    };
    let (before, other) = (replaced("replaced").await, replaced("other").await);
    let (restored, parents, kept) = sealed("restored", first, (first, before)).await;
    assert_eq!((parents, kept), (vec![first.unwrap(), before], true));
    let (over, parents, kept) = sealed("on top", Some(restored), (first, other)).await;
    assert_eq!((parents, kept), (vec![restored, other], false));

    harness.reconnect(&offline, owner.token()).await;
    offline.fetch_history(theirs.unwrap()).await.unwrap();
    let (_, parents, kept) = sealed("both", theirs, (first, over)).await;
    let with = vec![theirs.unwrap(), over, restored, before];
    assert_eq!((parents, kept), (with, true));

    // The phone saved first again: the next merge keeps what waits, and not the one it replaces.
    let later = TextBlock::of("theirs again");
    let later = phone.save(note, &later, theirs).await.unwrap().published();
    offline.fetch_history(later.unwrap()).await.unwrap();
    let (_, parents, kept) = sealed("both again", later, (first, over)).await;
    let with = vec![later.unwrap(), over, restored, before];
    assert_eq!((parents, kept), (with, true));

    harness.stop().await;
}

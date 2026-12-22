use super::*;

use be_block_store::{FileStore, ObjectStore};
use be_type_text::{TextBlock, TextContent};

/// The server lets a merge go once a later head replaced it, with the side it brought in, which
/// a device that only followed the merge never held. An edit that device made on it offline is
/// refused for the head's sake and merged, not held back for good for the object that is gone.
#[tokio::test]
async fn an_offline_edit_on_a_merge_whose_stash_the_server_pruned_reaches_it() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let refs = refs::RefsDb::memory();
    let store = MemoryStore::new();
    let laptop = harness.device(&owner, &refs, &store).await;
    let team = workspace(&laptop, "Team").await;
    let note = laptop
        .create::<TextContent>(BlockParent::Block(team))
        .await
        .unwrap();
    let base = saved(&laptop, note, &["one"]).await[0];

    let phone = harness.second(&owner).await;
    let side_text = TextBlock::of("one\nside").encode();
    let side = phone
        .stash(
            note,
            Write::encoded(
                TextContent::CONTENT_TYPE,
                side_text.as_slice(),
                Some(base),
            ),
        )
        .await
        .unwrap();
    let merge = phone
        .write(
            note,
            Write::encoded(
                TextContent::CONTENT_TYPE,
                side_text.as_slice(),
                Some(base),
            )
            .merging(Some(base), side),
        )
        .await
        .unwrap()
        .published()
        .unwrap();
    laptop.load_head(note, merge).await.unwrap();
    drop(laptop);

    let offline = harness.offline(&owner, &refs, &store);
    let ours = match offline
        .save(note, &TextBlock::of("one\nside\nlaptop"), Some(merge))
        .await
        .unwrap()
    {
        Saved::Kept(ours) => ours,
        saved => panic!("offline it is kept: {saved:?}"),
    };
    let theirs = saved_from(&phone, note, Some(merge), &["phone\none\nside"]).await[0];
    let objects = FileStore::open(harness.server.directory.join("objects")).unwrap();
    objects.remove(side.hash()).unwrap();

    harness.reconnect(&offline, owner.token()).await;
    assert_eq!(
        offline.drain(|_| false).await.unwrap(),
        vec![Drained::Diverged {
            block: note,
            local: ours,
            remote: Some(theirs),
        }]
    );

    harness.stop().await;
}

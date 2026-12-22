use super::*;

use be_block_store::{FileStore, ObjectStore};
use be_type_text::{TextBlock, TextContent};

/// A device heard of a head as its connection went, and never had the commit. What it edits on
/// it is sealed all the same, offline as well as once it is back and the server has let that
/// commit go: it changed none of the block's definitions, and a merge takes the server's.
#[tokio::test]
async fn an_offline_edit_on_a_head_the_device_never_had_is_sealed() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let phone = harness.second(&owner).await;
    for back in [false, true] {
        let refs = refs::RefsDb::memory();
        let store = MemoryStore::new();
        let laptop = harness.device(&owner, &refs, &store).await;
        let team = workspace(&laptop, "Team").await;
        let note = laptop
            .create::<TextContent>(BlockParent::Block(team))
            .await
            .unwrap();
        let base = saved(&laptop, note, &["one"]).await[0];
        drop(laptop);

        let heard = saved_from(&phone, note, Some(base), &["one\ntwo"]).await[0];
        let theirs = saved_from(&phone, note, Some(heard), &["phone\none\ntwo"]).await[0];
        let objects = FileStore::open(harness.server.directory.join("objects")).unwrap();
        objects.remove(heard.hash()).unwrap();
        let offline = harness.offline(&owner, &refs, &store);
        if back {
            harness.reconnect(&offline, owner.token()).await;
        }
        let edit = TextBlock::of("one\ntwo\nlaptop");
        let write = Write::encoded(TextContent::CONTENT_TYPE, edit.parts(), Some(heard));
        let Sealed::Sealed(ours) = offline.seal(note, write).await.unwrap() else {
            panic!("the edit is sealed");
        };
        if !back {
            harness.reconnect(&offline, owner.token()).await;
        }
        assert_eq!(
            offline.drain(|_| false).await.unwrap(),
            vec![Drained::Diverged {
                block: note,
                local: ours,
                remote: Some(theirs),
            }]
        );
    }

    harness.stop().await;
}

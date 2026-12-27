use be_block_content::Part;
use be_block_protocol::Listing;
use be_block_store::{ObjectStore, StoreError};
use be_type_text::TextContent;

use super::*;

/// A store whose copy of one object is damaged.
#[derive(Clone)]
struct Damaged {
    store: MemoryStore,
    object: Hash,
}

impl ObjectStore for Damaged {
    fn put(&self, bytes: &[u8]) -> Result<Hash, StoreError> {
        self.store.put(bytes)
    }

    fn get(&self, hash: Hash) -> Result<Option<Vec<u8>>, StoreError> {
        let mut bytes = self.store.get(hash)?;
        if hash == self.object
            && let Some(last) = bytes.as_mut().and_then(|bytes| bytes.last_mut())
        {
            *last ^= 1;
        }
        Ok(bytes)
    }

    fn has(&self, hash: Hash) -> Result<bool, StoreError> {
        self.store.has(hash)
    }

    fn remove(&self, hash: Hash) -> Result<(), StoreError> {
        self.store.remove(hash)
    }

    fn identity(&self) -> Option<Vec<u8>> {
        self.store.identity()
    }
}

/// A blank written over a head that does not open waits in the outbox as one told whole: sent
/// after a restart, it needs nothing of that head, and what it referenced goes.
#[tokio::test]
async fn a_reset_kept_in_the_outbox_lands_after_a_restart() {
    let harness = Harness::start().await;
    let owner = harness.owner("resetter@example.com").await;
    let refs = refs::RefsDb::memory();
    let store = MemoryStore::new();
    let laptop = harness.device(&owner, &refs, &store).await;
    let block = laptop.create::<TextContent>(BlockParent::Root).await;
    let block = block.unwrap();
    let blank = NewContent::of(&TextContent::default(), laptop.organization());
    let content = NewContent {
        parts: Part::node(vec![
            Part::from(b"what is".as_slice()),
            Part::from(b" damaged".as_slice()),
        ]),
        references: vec![block],
        ..blank.clone()
    };
    let saved = laptop
        .force_update(block, TextContent::CONTENT_TYPE, &content)
        .await;
    let Ok(Saved::Published(head)) = saved else {
        panic!("the head reached the server: {saved:?}");
    };
    let loaded = laptop.load_head(block, head).await.unwrap();
    let object = loaded.manifest.root.expect("it has content").hash();
    drop(laptop);

    let store = Damaged { store, object };
    let offline = harness.offline(&owner, &refs, &store);
    let saved = offline
        .reset(block, TextContent::CONTENT_TYPE, Some(head), &blank)
        .await;
    let Ok(Saved::Kept(reset)) = saved else {
        panic!("it waits in the outbox: {saved:?}");
    };
    drop(offline);

    let restarted = harness.offline(&owner, &refs, &store);
    harness.reconnect(&restarted, owner.token()).await;
    restarted.drain(|_| false).await.unwrap();
    assert_eq!(restarted.pending().operations, 0, "the commit published");
    assert_eq!(restarted.remote_head(block).await.unwrap(), Some(reset));
    let listed = restarted.list(Listing::References(block)).await;
    assert_eq!(listed.unwrap(), []);

    harness.stop().await;
}

use super::*;

use crate::transfer::SavedBlock;
use be_block_content::{BlockContent, BlockMetadata};
use be_type_text::{TextBlock, TextContent};

/// A store whose `sync` takes a call to the disk for each object put, as a guest's does.
#[derive(Clone, Default)]
struct Slow {
    inner: MemoryStore,
    unsynced: Arc<std::sync::Mutex<std::collections::HashSet<Hash>>>,
    /// The calls to the disk made since the importer last let others in.
    held: Arc<AtomicUsize>,
}

impl ObjectStore for Slow {
    fn put(&self, bytes: &[u8]) -> Result<Hash, StoreError> {
        let hash = self.inner.put(bytes)?;
        self.unsynced.lock().unwrap().insert(hash);
        Ok(hash)
    }

    fn get(&self, hash: Hash) -> Result<Option<Vec<u8>>, StoreError> {
        self.inner.get(hash)
    }

    fn has(&self, hash: Hash) -> Result<bool, StoreError> {
        self.inner.has(hash)
    }

    fn remove(&self, hash: Hash) -> Result<(), StoreError> {
        self.inner.remove(hash)
    }

    fn sync(&self, objects: &[Hash]) -> Result<(), StoreError> {
        let mut unsynced = self.unsynced.lock().unwrap();
        for hash in objects {
            self.held
                .fetch_add(usize::from(unsynced.remove(hash)), Ordering::Relaxed);
        }
        Ok(())
    }

    fn identity(&self) -> Option<Vec<u8>> {
        self.inner.identity()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_import_of_many_blocks_lets_others_in_between_its_disk_writes() {
    let harness = Harness::start().await;
    let store = Slow::default();
    let peer = Peer::connect(
        PeerConfig::new(
            &harness.url,
            identity("ann@example.com"),
            Credentials::Token(harness.server.register("ann@example.com", "Ann").await),
        ),
        store.clone(),
    )
    .await
    .unwrap();
    let blocks: Vec<_> = (0..20)
        .map(|n| {
            let saved = SavedBlock {
                id: Uuid::now_v7(),
                block_type: TextContent::CONTENT_TYPE,
                parent: None,
                metadata: BlockMetadata::named("Note"),
                references: Vec::new(),
                content: Some(TextBlock::of(&format!("note {n}")).encode()),
                log: Vec::new(),
            };
            (saved, BlockParent::Root)
        })
        .collect();
    store.held.store(0, Ordering::Relaxed);
    let (most, all) = (std::cell::Cell::new(0), std::cell::Cell::new(0));
    let queued = peer
        .queue_import(
            &blocks,
            |_, imported| panic!("a block was not kept: {imported:?}"),
            async || {
                let held = store.held.swap(0, Ordering::Relaxed);
                most.set(most.get().max(held));
                all.set(all.get() + held);
            },
        )
        .await;
    assert_eq!(queued.blocks().count(), 20);
    assert!(store.unsynced.lock().unwrap().is_empty(), "all are durable");
    assert!(
        all.get() >= 40,
        "each block's content and commit is written"
    );
    assert_eq!(most.get(), 1, "others were let in after each");
}

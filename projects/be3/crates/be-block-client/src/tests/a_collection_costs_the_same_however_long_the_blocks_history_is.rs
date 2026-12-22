use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use be_block_content::Part;
use be_block_store::{ObjectStore, StoreError};
use be_lib_parts::Hash;
use be_type_text::TextContent;

use super::*;

/// A store that counts the objects looked for or read.
#[derive(Clone, Default)]
struct Counting {
    inner: MemoryStore,
    looked: Arc<AtomicUsize>,
}

impl ObjectStore for Counting {
    fn put(&self, bytes: &[u8]) -> Result<Hash, StoreError> {
        self.inner.put(bytes)
    }

    fn get(&self, hash: Hash) -> Result<Option<Vec<u8>>, StoreError> {
        self.looked.fetch_add(1, Ordering::Relaxed);
        self.inner.get(hash)
    }

    fn has(&self, hash: Hash) -> Result<bool, StoreError> {
        self.looked.fetch_add(1, Ordering::Relaxed);
        self.inner.has(hash)
    }

    fn remove(&self, hash: Hash) -> Result<(), StoreError> {
        self.inner.remove(hash)
    }

    fn identity(&self) -> Option<Vec<u8>> {
        self.inner.identity()
    }
}

/// What a part writer sealed is named by the newest commit, so a collection finds it there: it
/// reads no more of a block with a long history than of one with a short one, though the commit
/// this device last read whole, whose history is as long, is the one before.
#[tokio::test]
async fn a_collection_costs_the_same_however_long_the_blocks_history_is() {
    let harness = Harness::start().await;
    let account = harness.owner("writer@example.com").await;
    let folder = workspace(&account, "Parts").await;
    let store = Counting::default();
    let refs = refs::RefsDb::memory();
    let owner = Peer::connect(harness.config(&account, &refs), store.clone())
        .await
        .unwrap();
    let block = owner
        .create::<TextContent>(BlockParent::Block(folder))
        .await
        .unwrap();
    let mut head = None;
    let mut looked = Vec::new();
    for (round, commits) in [2, 20].into_iter().enumerate() {
        for commit in 0..commits {
            let content = Part::from(format!("round {round}, commit {commit}").into_bytes());
            let written = owner
                .write(
                    block,
                    Write::encoded(TextContent::CONTENT_TYPE, content, head),
                )
                .await
                .unwrap();
            head = written.published();
        }
        let previous = head.expect("published");
        let mut writer = owner.part_writer(block).await.unwrap();
        // One chunk, so both rounds collect as many objects.
        writer.write(&pseudorandom(32, round as u64)).unwrap();
        // Pinned until the commit names it, so its objects stay noted for the collection.
        let written = writer.finish().unwrap();
        let part = written.part().expect("bytes were written");
        head = owner
            .write(
                block,
                Write::encoded(
                    TextContent::CONTENT_TYPE,
                    Part::node(vec![Part::from(b"a header".as_slice()), Part::Reused(part)]),
                    head,
                ),
            )
            .await
            .unwrap()
            .published();
        drop(written);
        assert!(owner.commits().vault().unnamed_count() > 0);
        owner.read_whole(block, previous);
        let before = store.looked.load(Ordering::Relaxed);
        assert_eq!(owner.collect_unnamed(&Default::default()).unwrap(), 0);
        looked.push(store.looked.load(Ordering::Relaxed) - before);
        assert_eq!(owner.commits().vault().unnamed_count(), 0, "found named");
    }
    assert_eq!(looked[0], looked[1], "objects looked for or read");
    harness.stop().await;
}

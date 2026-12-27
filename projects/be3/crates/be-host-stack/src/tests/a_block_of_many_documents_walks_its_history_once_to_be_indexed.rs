use super::*;

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use be_block_store::{MemoryStore, StoreError};
use be_lib_parts::Hash;

const ROWS: usize = 50;

/// A store that counts how often it was asked whether it has an object.
#[derive(Clone)]
struct Counting(MemoryStore, Arc<AtomicUsize>);

impl be_block_store::ObjectStore for Counting {
    fn put(&self, bytes: &[u8]) -> Result<Hash, StoreError> {
        self.0.put(bytes)
    }

    fn get(&self, hash: Hash) -> Result<Option<Vec<u8>>, StoreError> {
        self.0.get(hash)
    }

    fn has(&self, hash: Hash) -> Result<bool, StoreError> {
        self.1.fetch_add(1, Ordering::Relaxed);
        self.0.has(hash)
    }

    fn remove(&self, hash: Hash) -> Result<(), StoreError> {
        self.0.remove(hash)
    }

    fn identity(&self) -> Option<Vec<u8>> {
        self.0.identity()
    }
}

/// A large database is a document a row, and all of them are put again with each edit of it. Made
/// by a device whose clock is behind the one that wrote the block last, the edit's commit is told
/// to be the newer by its history.
#[test]
fn a_block_of_many_documents_walks_its_history_once_to_be_indexed() {
    let harness = Harness::start();
    let device = Device::online(&harness);
    let (workspace, index) = device.index_workspace();
    device.runtime.block_on(async {
        let store = Counting(device.store.clone(), Arc::default());
        let peer = be_block_client::Peer::connect(
            (device.config)().refs(device.refs.clone()),
            store.clone(),
        )
        .await
        .expect("the device signs in again");
        let block = Uuid::new_v4();
        peer.create_with_id::<be_type_text::TextContent>(
            block,
            be_block_graph::BlockParent::Block(workspace),
        )
        .await
        .expect("the block is made");
        let (mut head, mut asked) = (None, Vec::new());
        let now = be_block_commit::now_milliseconds();
        for (edit, time) in [now, now + 1, now - 1, now - 2].into_iter().enumerate() {
            let content = be_type_text::TextBlock::of(&format!("edit {edit}"));
            let saved = peer.save(block, &content, head).await;
            head = saved.expect("the edit is saved").published();
            let commit = be_lib_search::Commit {
                time,
                id: *head.expect("the edit is published").hash().as_bytes(),
            };
            let put = (0..ROWS).map(|row| be_lib_search::Put {
                doc: be_lib_search::DocId {
                    block: block.as_bytes().to_vec(),
                    key: format!("row {row}"),
                },
                commit,
                source: None,
                text: Some(be_lib_search::Text {
                    name: String::new(),
                    body: format!("row{row} edit{edit}"),
                }),
                partial: false,
            });
            let batch = be_lib_search::Batch {
                put: put.collect(),
                ..be_lib_search::Batch::default()
            };
            let before = store.1.load(Ordering::Relaxed);
            // No merge is made with it, so each write reads the same but for the history.
            let written = crate::search::write(&peer, index, batch, 0).await;
            assert_eq!(written, Ok(Some(Vec::new())));
            asked.push(store.1.load(Ordering::Relaxed) - before);
        }
        let query = be_lib_search::Query::parse("edit3");
        let found = crate::search::search_index(&peer, index, None, &query, ROWS + 1).await;
        let found = found.expect("the search answers").len();
        assert_eq!(found, ROWS, "the last edit won");
        for behind in &asked[2..] {
            assert!(*behind < asked[1] + ROWS, "{asked:?}");
        }
    });
}

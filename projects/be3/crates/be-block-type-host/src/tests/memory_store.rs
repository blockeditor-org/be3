use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use be_block_store::{ObjectStore, StoreError};
use be_lib_parts::Hash;

/// be-block-store's store in memory, which a test can have answer other bytes for an object, as
/// for one that no build here would make.
#[derive(Clone, Default)]
pub struct MemoryStore {
    held: be_block_store::MemoryStore,
    instead: Arc<Mutex<HashMap<Hash, Vec<u8>>>>,
}

impl MemoryStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Has `hash` read as `bytes` from now on.
    pub fn answer(&self, hash: Hash, bytes: Vec<u8>) {
        self.instead.lock().unwrap().insert(hash, bytes);
    }
}

impl ObjectStore for MemoryStore {
    fn put(&self, bytes: &[u8]) -> Result<Hash, StoreError> {
        self.held.put(bytes)
    }

    fn get(&self, hash: Hash) -> Result<Option<Vec<u8>>, StoreError> {
        match self.instead.lock().unwrap().get(&hash) {
            Some(bytes) => Ok(Some(bytes.clone())),
            None => self.held.get(hash),
        }
    }

    fn has(&self, hash: Hash) -> Result<bool, StoreError> {
        self.held.has(hash)
    }

    fn remove(&self, hash: Hash) -> Result<(), StoreError> {
        self.held.remove(hash)
    }

    fn identity(&self) -> Option<Vec<u8>> {
        self.held.identity()
    }
}

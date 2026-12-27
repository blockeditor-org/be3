use std::sync::{Arc, Mutex};

use super::*;
use crate::store::Unsynced;

/// A process that stops before it syncs leaves its files in the store, which the next finds there
/// and does not write again: its first sync takes them all the same.
#[test]
fn what_an_earlier_process_wrote_is_synced_before_it_is_told_of() {
    let root = std::env::temp_dir().join(format!("be-store-test-{}", Uuid::new_v4()));
    let open = || {
        let unsynced = Arc::new(Mutex::new(Unsynced::default()));
        let store = FileStore::opened(root.clone(), Some(Arc::clone(&unsynced)));
        (store.unwrap(), unsynced)
    };
    let calls = |unsynced: &Mutex<Unsynced>| unsynced.lock().unwrap().calls;
    let (before, _) = open();
    before.put(b"never synced").unwrap();
    drop(before);

    let (store, unsynced) = open();
    let hash = store.put(b"never synced").unwrap();
    store.sync(&[]).unwrap();
    assert_eq!(calls(&unsynced), 0);
    store.sync(&[hash]).unwrap();
    assert_eq!(calls(&unsynced), 1);
    // Nothing is left to sync until more is written.
    store.put(b"never synced").unwrap();
    store.sync(&[hash]).unwrap();
    assert_eq!(calls(&unsynced), 1);
    let more = store.put(b"more").unwrap();
    store.sync(&[hash]).unwrap();
    assert_eq!(calls(&unsynced), 1);
    store.sync(&[more]).unwrap();
    assert_eq!(calls(&unsynced), 2);
    std::fs::remove_dir_all(&root).unwrap();
}

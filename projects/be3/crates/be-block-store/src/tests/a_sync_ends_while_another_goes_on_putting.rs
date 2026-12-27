use super::*;

/// A sync is of the objects it is asked for: on a server others keep putting theirs meanwhile.
#[test]
fn a_sync_ends_while_another_goes_on_putting() {
    let root = std::env::temp_dir().join(format!("be-store-test-{}", Uuid::new_v4()));
    let store = FileStore::open(&root).unwrap();
    let synced = std::sync::atomic::AtomicBool::new(false);
    let (began, beginning) = std::sync::mpsc::channel();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let mut bytes = 0_u64;
            while !synced.load(std::sync::atomic::Ordering::Relaxed) {
                store.put(&bytes.to_be_bytes()).unwrap();
                bytes += 1;
                let _ = began.send(());
            }
        });
        beginning.recv().unwrap();
        let object = store.put(b"an upload").unwrap();
        for _ in 0..5 {
            store.sync(&[object]).unwrap();
        }
        synced.store(true, std::sync::atomic::Ordering::Relaxed);
    });
    std::fs::remove_dir_all(&root).unwrap();
}

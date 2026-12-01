use std::{collections::HashSet, sync::atomic::AtomicUsize};

use super::*;

/// One owner's part writer finds a chunk missing, and before it notes the chunk another owner's
/// vault over the same store puts the same bytes whole, claiming nothing since nothing is noted
/// yet. The writer notes the chunk and the process stops before it looks again. The ledger
/// keeps no note of it, so the first owner's first collection after the restart removes
/// nothing the other owner's write names.
#[test]
fn a_part_put_by_another_owner_before_a_writer_stops_between_its_looks_is_not_collected() {
    let store = MemoryStore::new();
    let ledger = Arc::new(Kept::default());
    let unnamed = Unnamed::with_ledger(ledger.clone()).unwrap();
    let interrupting = Interrupting {
        inner: store.clone(),
        during: Arc::default(),
    };
    let first = Vault::new(interrupting.clone(), keys(1))
        .with_chunker(ChunkerConfig::SMALL)
        .with_unnamed(unnamed.clone(), Hash::of(b"first"));
    let second = Arc::new(
        Vault::new(store.clone(), keys(1))
            .with_chunker(ChunkerConfig::SMALL)
            .with_unnamed(unnamed, Hash::of(b"second")),
    );
    let bytes = Arc::new(pseudorandom(8 * 1024, 13));

    // The first look lets the other owner put the bytes; the second stops the process.
    let looks = Arc::new(AtomicUsize::new(0));
    let manifest = Arc::new(Mutex::new(None));
    *interrupting.during.lock().unwrap() = Some(Box::new({
        let second = Arc::clone(&second);
        let bytes = Arc::clone(&bytes);
        let manifest = Arc::clone(&manifest);
        move || match looks.fetch_add(1, Ordering::Relaxed) {
            0 => {
                let written = second.write(id(1), CONTENT, bytes.as_slice()).unwrap();
                *manifest.lock().unwrap() = Some(written);
            }
            _ => panic!("the process stops between the writer's looks"),
        }
    }));
    let stopped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut writer = first.part_writer(id(1)).unwrap();
        writer.write(&bytes).unwrap();
        writer.finish().unwrap();
    }));
    assert!(stopped.is_err(), "the writer did not look twice");
    // Poisoned by the stop, which panicked while the store held it.
    *interrupting
        .during
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    let manifest = manifest.lock().unwrap().take().expect("put meanwhile");

    let restarted = Vault::new(store.clone(), keys(1)).with_unnamed(
        Unnamed::with_ledger(ledger).unwrap(),
        Hash::of(b"first"),
    );
    assert_eq!(restarted.collect(|_| Ok(HashSet::new())).unwrap(), 0);
    for object in second.objects(&manifest).unwrap() {
        assert!(store.has(object).unwrap(), "{object} stays");
    }
}

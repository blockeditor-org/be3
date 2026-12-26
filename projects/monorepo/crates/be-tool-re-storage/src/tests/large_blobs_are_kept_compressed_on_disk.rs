use super::*;

/// Bytes that compress about as well as a binary: a repeating text with a counter in it.
fn compressible(size: usize) -> Vec<u8> {
    (0..)
        .flat_map(|line: u32| format!("line {line} of a large blob\n").into_bytes())
        .take(size)
        .collect()
}

#[tokio::test]
async fn large_blobs_are_kept_compressed_on_disk() {
    let dir = TempDir::new();
    let clock = TestClock::new(1000);
    let (small, large) = (b"small".to_vec(), compressible(1 << 20));
    let (small_key, large_key) = {
        let store = open(dir.path(), &clock, 1 << 30, 0);
        let keys = (put(&store, &small).await, put(&store, &large).await);
        // What eviction counts is what the disk holds: the large blob takes a fraction of its size there.
        let state = store.state();
        let on_disk: u64 = state.bytes.iter().sum();
        assert_eq!(state.blob_bytes, (small.len() + large.len()) as u64);
        assert!(on_disk < state.blob_bytes / 4, "{on_disk} bytes on disk");
        store.flush();
        keys
    };
    let shard = dir
        .path()
        .join("cas")
        .join(format!("{:02x}", large_key.hash[0]));
    assert!(
        shard
            .join(format!("{}.zst", large_key.file_name()))
            .exists()
    );
    let shard = dir
        .path()
        .join("cas")
        .join(format!("{:02x}", small_key.hash[0]));
    assert!(shard.join(small_key.file_name()).exists());

    // After a restart each is read back whole, and a part of the large one from inside it.
    let store = open(dir.path(), &clock, 1 << 30, 0);
    assert_eq!(store.read(&small_key).await, Some(small));
    assert_eq!(store.read(&large_key).await.as_ref(), Some(&large));
    let mut parts = store
        .read_stream(&large_key, 1000, 300_000)
        .await
        .expect("held");
    let mut data = Vec::new();
    while let Some(part) = parts.recv().await {
        data.extend(part.expect("a part"));
    }
    assert_eq!(data, large[1000..301_000]);
}

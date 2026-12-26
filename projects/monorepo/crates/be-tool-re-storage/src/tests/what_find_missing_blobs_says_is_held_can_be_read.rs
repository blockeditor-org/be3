use super::*;
use tokio_stream::StreamExt as _;

/// Bytes that compress well, different for each `seed`, so that a blob of them is kept compressed.
fn compressible(seed: u8, size: usize) -> Vec<u8> {
    (0..)
        .flat_map(|line: u32| format!("blob {seed}, line {line}\n").into_bytes())
        .take(size)
        .collect()
}

/// Whether FindMissingBlobs says the server holds `key`.
async fn found(channel: &Channel, key: Key) -> bool {
    cas(channel)
        .find_missing_blobs(re::FindMissingBlobsRequest {
            blob_digests: vec![key.digest()],
            ..Default::default()
        })
        .await
        .expect("answered")
        .into_inner()
        .missing_blob_digests
        .is_empty()
}

/// `key`'s bytes as BatchReadBlobs and ByteStream's Read each give them, as a worker fetching an input reads them.
async fn read_both_ways(channel: &Channel, key: Key) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
    let response = cas(channel)
        .batch_read_blobs(re::BatchReadBlobsRequest {
            digests: vec![key.digest()],
            ..Default::default()
        })
        .await
        .expect("answered")
        .into_inner()
        .responses
        .remove(0);
    let batch = (response.status.expect("a status").code == tonic::Code::Ok as i32)
        .then_some(response.data);
    let streamed = match byte_stream(channel)
        .read(bytestream::ReadRequest {
            resource_name: format!("blobs/{}/{}", key.hex(), key.size),
            read_offset: 0,
            read_limit: 0,
        })
        .await
    {
        Ok(stream) => {
            let mut stream = stream.into_inner();
            let mut data = Vec::new();
            while let Some(part) = stream.next().await {
                data.extend(part.expect("a part").data);
            }
            Some(data)
        }
        Err(status) => {
            assert_eq!(status.code(), tonic::Code::NotFound);
            None
        }
    };
    (batch, streamed)
}

#[tokio::test]
async fn what_find_missing_blobs_says_is_held_can_be_read() {
    let dir = TempDir::new();
    let clock = TestClock::new(1000);
    // Two large blobs, kept compressed, and two small ones, kept as they are.
    let blobs = [
        compressible(1, 1 << 20),
        compressible(2, 1 << 20),
        b"small one".to_vec(),
        b"small two".to_vec(),
    ];
    let keys = blobs.clone().map(|data| Key::of(&data));
    let on_disk = {
        let store = open(dir.path(), &clock, 1 << 30, 100);
        for data in &blobs {
            put(&store, data).await;
        }
        store.flush();
        store.state().bytes.iter().sum::<u64>()
    };

    // The store fills once one more small blob arrives, and is back under its size once the blobs used outside the
    // window go. Before it fills, FindMissingBlobs confirms one of each kind, later than the others were written: an
    // answer that a blob is held keeps it for the window.
    let store = open(dir.path(), &clock, on_disk + 50, 100);
    let channel = serve(store.clone(), None).await;
    clock.set(1080);
    assert!(found(&channel, keys[0]).await);
    assert!(found(&channel, keys[2]).await);
    clock.set(1150);
    put(&store, &[3; 100]).await;
    store.evict();

    // Eviction took the large blob nobody was told of within the window (the small one too, perhaps), and kept the two
    // that were.
    let mut gone = Vec::new();
    for key in keys {
        gone.push(!found(&channel, key).await);
    }
    assert_eq!((gone[0], gone[1], gone[2]), (false, true, false));

    // Whatever FindMissingBlobs says, a read of each blob agrees, compressed or not.
    for ((key, data), gone) in keys.into_iter().zip(&blobs).zip(gone) {
        let expected = (!gone).then(|| data.clone());
        assert_eq!(
            read_both_ways(&channel, key).await,
            (expected.clone(), expected),
            "{key:?}"
        );
    }
}

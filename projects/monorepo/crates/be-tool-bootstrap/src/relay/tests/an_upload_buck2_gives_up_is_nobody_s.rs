use super::*;

/// buck2 cancels an upload, as when its build is stopped: whoever waited for it asks the server at once.
#[tokio::test]
async fn an_upload_buck2_gives_up_is_nobody_s() {
    let (cache, _) = cache_holding(&[]);
    let write = bytes_field(Vec::new(), 1, b"uploads/u/blobs/a/1");
    let entry = bytes_field(bytes_field(Vec::new(), 1, &digest("a", 1)), 2, b"x");
    let update = bytes_field(Vec::new(), 2, &entry);
    for (path, request) in [(WRITE_PATH, write), (BATCH_UPDATE_PATH, update)] {
        let (arrived, mut arrival) = tokio::sync::mpsc::unbounded_channel();
        let server = FakeServer::waiting(move |_, _| {
            arrived.send(()).unwrap();
            Box::pin(std::future::pending())
        });
        let results = ActionResults::new(Arc::clone(&cache));
        let request = frame(&request);
        tokio::select! {
            _ = through(&server, &cache, &results, path, &request) => unreachable!(),
            _ = arrival.recv() => {}
        }
        let (ask, waits) = cache.claim(&keys(&["a/1"]));
        assert_eq!(ask, ["a/1"], "{path}");
        assert!(waits.is_empty(), "{path}");
        cache.release(&ask);
    }
}

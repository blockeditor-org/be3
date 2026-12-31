use super::*;

#[tokio::test]
async fn concurrent_callers_upload_a_shared_blob_once() {
    let (cache, _) = cache_holding(&[]);
    let server = FakeCas::holding(&[]);
    let request = find_missing_request(&digests_of(&["x/9"]));
    let ask = {
        let server = Arc::clone(&server);
        move |request: Vec<u8>| {
            let answer = server.answer(&request);
            async move { Ok(answer) }
        }
    };
    let first = cache.find_missing(&request, ask.clone()).await.unwrap();
    assert_eq!(keys_of(&first, 2), ["x/9"]);
    // A second caller asks while the first uploads: it waits, and hears nothing is missing once the upload lands.
    let second = tokio::spawn({
        let cache = Arc::clone(&cache);
        async move { cache.find_missing(&request, ask).await.unwrap() }
    });
    for _ in 0..10 {
        tokio::task::yield_now().await;
    }
    assert!(
        !second.is_finished(),
        "the second caller did not wait for the upload"
    );
    cache.mark_present(&keys(&["x/9"]));
    assert!(second.await.unwrap().is_empty());
    assert_eq!(server.asked(), ["x/9"]);
}

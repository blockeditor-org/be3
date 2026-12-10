use super::*;

#[tokio::test]
async fn a_waiter_asks_itself_when_the_upload_fails() {
    let (cache, _) = cache_holding(&[]);
    let server = FakeCas::holding(&[]);
    let request = find_missing_request(&digests_of(&["y/5"]));
    let ask = {
        let server = Arc::clone(&server);
        move |request: Vec<u8>| {
            let answer = server.answer(&request);
            async move { Ok(answer) }
        }
    };
    cache.find_missing(&request, ask.clone()).await.unwrap();
    let waiter = tokio::spawn({
        let cache = Arc::clone(&cache);
        async move { cache.find_missing(&request, ask).await.unwrap() }
    });
    for _ in 0..10 {
        tokio::task::yield_now().await;
    }
    // The first caller's upload failed.
    cache.release(&keys(&["y/5"]));
    assert_eq!(
        keys_of(&waiter.await.unwrap(), 2),
        ["y/5"],
        "the waiter must hear it is missing, to upload it"
    );
}

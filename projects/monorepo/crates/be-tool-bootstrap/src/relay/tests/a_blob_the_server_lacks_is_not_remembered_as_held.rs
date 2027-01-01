use super::*;

#[tokio::test]
async fn a_blob_the_server_lacks_is_not_remembered_as_held() {
    let (cache, _) = cache_holding(&[]);
    let server = FakeCas::holding(&["held/1"]);
    cache
        .find_missing(
            &find_missing_request(&digests_of(&["held/1", "lost/2"])),
            |request| {
                let answer = server.answer(&request);
                async move { Ok(answer) }
            },
        )
        .await
        .unwrap();
    // The caller told it is missing did not upload it.
    cache.release(&keys(&["lost/2"]));
    assert!(cache.holds("held/1"));
    assert!(!cache.holds("lost/2"));
}

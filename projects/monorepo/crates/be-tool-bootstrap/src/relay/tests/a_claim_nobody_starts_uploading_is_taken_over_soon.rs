use super::*;

/// buck2 asks about a download's digest to learn whether to download it, hears it is missing, downloads it, and asks
/// again before uploading it: the second question must not wait long on the first, nor hear the blob is held.
#[tokio::test]
async fn a_claim_nobody_starts_uploading_is_taken_over_soon() {
    let (cache, _) = cache_holding(&[]);
    let server = FakeCas::holding(&[]);
    let request = find_missing_request(&digests_of(&["dl/17"]));
    let ask = |request: Vec<u8>| {
        let answer = server.answer(&request);
        async move { Ok(answer) }
    };
    let answer = cache.find_missing(&request, ask).await.unwrap();
    assert_eq!(keys_of(&answer, 2), ["dl/17"]);
    let (_, waits) = cache.claim(&keys(&["dl/17"]));
    assert_eq!(
        waits.len(),
        1,
        "a caller asking just after the first did not wait for its upload"
    );
    cache.clock.advance(START_FOR + Duration::from_secs(1));
    let answer = cache.find_missing(&request, ask).await.unwrap();
    assert_eq!(
        keys_of(&answer, 2),
        ["dl/17"],
        "the second must hear it is missing, to upload it"
    );
    assert_eq!(server.asked(), ["dl/17", "dl/17"]);
}

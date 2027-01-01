use super::*;

/// The whole path: a call through the relay, with the server's answer in a gRPC response.
#[tokio::test]
async fn handle_answers_find_missing_blobs_over_grpc() {
    let (cache, _) = cache_holding(&["a/1"]);
    let server = FakeServer::new(|_, body| {
        let messages = split_messages(body).unwrap().unwrap();
        let missing = if keys_of(messages[0], 2).contains(&"c/3".to_owned()) {
            bytes_field(Vec::new(), 2, &digest("c", 3))
        } else {
            Vec::new()
        };
        Reply::messages(&[&missing], 0, &[])
    });
    let results = ActionResults::new(Arc::clone(&cache));
    let request = |keys: &[&str]| frame(&find_missing_request(&digests_of(keys)));
    let answered = through(
        &server,
        &cache,
        &results,
        FIND_MISSING_PATH,
        &request(&["a/1"]),
    )
    .await;
    assert!(
        answered.message().is_empty(),
        "want an empty answer from the cache"
    );
    assert!(server.calls().is_empty());
    let answered = through(
        &server,
        &cache,
        &results,
        FIND_MISSING_PATH,
        &request(&["a/1", "c/3"]),
    )
    .await;
    assert_eq!(keys_of(&answered.message(), 2), ["c/3"]);
    assert_eq!(server.calls().len(), 1);
}

use super::*;

#[tokio::test]
async fn an_execute_refused_without_naming_blobs_forgets_all() {
    let (cache, log) = cache_holding(&["a/1", "b/2"]);
    through_cache(
        &cache,
        EXECUTE_PATH,
        &execute_request(&digest("act", 142)),
        || {
            Reply::messages(
                &[&bytes_field(Vec::new(), 1, b"operations/1")],
                9,
                &[("grpc-message", "missing")],
            )
        },
    )
    .await;
    assert_eq!(asked_after(&cache, &["a/1", "b/2"]).await, ["a/1", "b/2"]);
    let log = log.lock().unwrap();
    assert!(log.len() == 1 && log[0].contains("forgot all 2"), "{log:?}");
}

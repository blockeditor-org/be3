use super::*;

/// Answers that do not say a blob is missing leave the cache as it was.
#[tokio::test]
async fn other_failures_forget_nothing() {
    let (cache, log) = cache_holding(&["a/1"]);
    through_cache(
        &cache,
        EXECUTE_PATH,
        &execute_request(&digest("act", 142)),
        || Reply::status_with(14, &[("grpc-message", "unavailable")]),
    )
    .await;
    through_cache(
        &cache,
        "/build.bazel.remote.execution.v2.ActionCache/GetActionResult",
        &frame(&[]),
        || Reply::status(5),
    )
    .await;
    assert!(asked_after(&cache, &["a/1"]).await.is_empty());
    assert!(log.lock().unwrap().is_empty());
}

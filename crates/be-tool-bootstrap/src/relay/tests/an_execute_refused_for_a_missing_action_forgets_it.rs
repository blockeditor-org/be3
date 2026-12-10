use super::*;

#[tokio::test]
async fn an_execute_refused_for_a_missing_action_forgets_it() {
    let (cache, log) = cache_holding(&["act/142", "in/7", "other/3"]);
    let details = base64(&missing_status(&["act/142", "in/7"]));
    let answered = through_cache(
        &cache,
        EXECUTE_PATH,
        &execute_request(&digest("act", 142)),
        move || {
            Reply::status_with(
                9,
                &[
                    (
                        "grpc-message",
                        "Action act-142 is missing from CAS; client should re-upload it and retry",
                    ),
                    ("grpc-status-details-bin", &details),
                ],
            )
        },
    )
    .await;
    assert_eq!(
        answered.status().as_deref(),
        Some("9"),
        "buck2 was not told FAILED_PRECONDITION"
    );
    assert_eq!(
        asked_after(&cache, &["act/142", "in/7", "other/3"]).await,
        ["act/142", "in/7"],
        "other/3 is answered from the cache"
    );
    let log = log.lock().unwrap();
    assert_eq!(log.len(), 1, "{log:?}");
    assert!(
        log[0].contains("act/142")
            && log[0].contains("in/7")
            && log[0].contains("FAILED_PRECONDITION"),
        "{log:?}"
    );
}

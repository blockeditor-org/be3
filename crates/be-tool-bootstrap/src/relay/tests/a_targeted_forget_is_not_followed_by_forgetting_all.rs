use super::*;

/// An Operation that named what was missing, then a call ending FAILED_PRECONDITION: the second forgets nothing more.
#[tokio::test]
async fn a_targeted_forget_is_not_followed_by_forgetting_all() {
    let (cache, log) = cache_holding(&["dir/40", "other/3"]);
    let operation = bytes_field(Vec::new(), 4, &missing_status(&["dir/40"]));
    through_cache(
        &cache,
        EXECUTE_PATH,
        &execute_request(&digest("act", 142)),
        move || Reply::messages(&[&operation], 9, &[]),
    )
    .await;
    assert_eq!(
        asked_after(&cache, &["dir/40", "other/3"]).await,
        ["dir/40"]
    );
    assert_eq!(log.lock().unwrap().len(), 1);
}

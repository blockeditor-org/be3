use super::*;

/// A worker that found an input missing answers in the Operation: done, its ExecuteResponse's status
/// FAILED_PRECONDITION, and the call itself OK.
#[tokio::test]
async fn an_operation_that_found_an_input_missing_forgets_it() {
    let (cache, _) = cache_holding(&["dir/40", "act/142", "other/3"]);
    let execute_response = bytes_field(Vec::new(), 3, &missing_status(&["dir/40"]));
    let any = bytes_field(
        bytes_field(
            Vec::new(),
            1,
            b"type.googleapis.com/build.bazel.remote.execution.v2.ExecuteResponse",
        ),
        2,
        &execute_response,
    );
    let operation = bytes_field(
        varint(bytes_field(Vec::new(), 1, b"operations/1"), 3, 1),
        5,
        &any,
    );
    let sent = operation.clone();
    let answered = through_cache(
        &cache,
        EXECUTE_PATH,
        &execute_request(&digest("act", 142)),
        move || Reply::messages(&[&sent], 0, &[]),
    )
    .await;
    assert_eq!(
        answered.message(),
        operation,
        "the Operation was not passed on as it was"
    );
    assert_eq!(
        asked_after(&cache, &["dir/40", "act/142", "other/3"]).await,
        ["act/142", "dir/40"]
    );
}

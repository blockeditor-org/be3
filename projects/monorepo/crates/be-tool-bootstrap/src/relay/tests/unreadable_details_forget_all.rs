use super::*;

/// Details that cannot be read do not stop the relay forgetting: it forgets everything.
#[tokio::test]
async fn unreadable_details_forget_all() {
    let bad_violation = bytes_field(
        bytes_field(
            Vec::new(),
            1,
            b"type.googleapis.com/google.rpc.PreconditionFailure",
        ),
        2,
        &[0x0a, 0x03, 0x12, 0x7f],
    );
    for (name, details) in [
        ("not base64", "%%% not base64 %%%".to_owned()),
        ("not a Status", base64(&[0xff, 0xff, 0xff])),
        (
            "a bad Any",
            base64(&bytes_field(Vec::new(), 3, &[0x0a, 0x7f])),
        ),
        (
            "a bad violation",
            base64(&bytes_field(Vec::new(), 3, &bad_violation)),
        ),
    ] {
        let (cache, log) = cache_holding(&["a/1", "b/2"]);
        through_cache(
            &cache,
            EXECUTE_PATH,
            &execute_request(&digest("act", 142)),
            move || Reply::status_with(9, &[("grpc-status-details-bin", &details)]),
        )
        .await;
        assert_eq!(
            asked_after(&cache, &["a/1", "b/2"]).await,
            ["a/1", "b/2"],
            "{name}"
        );
        assert_eq!(log.lock().unwrap().len(), 1, "{name}: forgotten once");
    }
}

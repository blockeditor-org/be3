use super::*;

/// A Read that began answering, then ended NOT_FOUND in its trailers.
#[tokio::test]
async fn a_read_ending_not_found_in_its_trailers_forgets_it() {
    let (cache, _) = cache_holding(&["out/9", "other/3"]);
    let read = frame(&bytes_field(Vec::new(), 1, b"main/blobs/out/9"));
    through_cache(&cache, READ_PATH, &read, || {
        Reply::messages(
            &[&bytes_field(Vec::new(), 10, b"part")],
            5,
            &[("grpc-message", "not found")],
        )
    })
    .await;
    assert_eq!(asked_after(&cache, &["out/9", "other/3"]).await, ["out/9"]);
}

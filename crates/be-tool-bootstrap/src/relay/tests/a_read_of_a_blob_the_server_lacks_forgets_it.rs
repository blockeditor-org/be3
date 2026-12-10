use super::*;

#[tokio::test]
async fn a_read_of_a_blob_the_server_lacks_forgets_it() {
    let (cache, _) = cache_holding(&["out/9", "other/3"]);
    let read = frame(&bytes_field(Vec::new(), 1, b"main/blobs/out/9"));
    through_cache(&cache, READ_PATH, &read, || {
        Reply::status_with(5, &[("grpc-message", "not found")])
    })
    .await;
    let entry = bytes_field(
        bytes_field(Vec::new(), 1, &digest("other", 3)),
        3,
        &varint(Vec::new(), 1, 5),
    );
    let batch = bytes_field(Vec::new(), 1, &entry);
    let request = frame(&bytes_field(Vec::new(), 2, &digest("other", 3)));
    through_cache(&cache, BATCH_READ_PATH, &request, move || {
        Reply::messages(&[&batch], 0, &[])
    })
    .await;
    assert_eq!(
        asked_after(&cache, &["out/9", "other/3"]).await,
        ["other/3", "out/9"]
    );
}

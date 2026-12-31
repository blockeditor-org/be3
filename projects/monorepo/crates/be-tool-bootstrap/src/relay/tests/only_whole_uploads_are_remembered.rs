use super::*;

/// An upload only marks a blob present when the server says it took all of it.
#[tokio::test]
async fn only_whole_uploads_are_remembered() {
    let (cache, _) = cache_holding(&[]);
    let write = async |name: &str, committed: i64, data: &str| {
        let request = bytes_field(
            varint(bytes_field(Vec::new(), 1, name.as_bytes()), 3, 1),
            4,
            data.as_bytes(),
        );
        let answer = varint(Vec::new(), 1, committed as u64);
        through_cache(&cache, WRITE_PATH, &frame(&request), move || {
            Reply::messages(&[&answer], 0, &[])
        })
        .await;
        let (key, _) = write_key(&request).unwrap();
        cache.holds(&key)
    };
    assert!(
        write("uploads/u/blobs/whole/4", 4, "abcd").await,
        "a whole Write was not remembered"
    );
    assert!(
        !write("uploads/u/blobs/short/4", 2, "abcd").await,
        "a Write the server committed two bytes of was remembered"
    );
    assert!(
        write("uploads/u/compressed-blobs/zstd/z/100", 3, "xyz").await,
        "a whole compressed Write was not remembered"
    );
    assert!(
        write("uploads/u/compressed-blobs/zstd/y/100", -1, "x").await,
        "a compressed Write committed as -1 was not remembered"
    );
    assert!(
        !write("uploads/u/compressed-blobs/zstd/x/100", 1, "xyz").await,
        "a short compressed Write was remembered"
    );

    // BatchUpdateBlobs: a blob refused, or left out of the answer, is not remembered.
    let mut request = Vec::new();
    for digest in digests_of(&["a/1", "b/1", "c/1"]) {
        append_bytes_field(
            &mut request,
            2,
            &bytes_field(bytes_field(Vec::new(), 1, &digest), 2, b"x"),
        );
    }
    let mut answer = bytes_field(Vec::new(), 1, &bytes_field(Vec::new(), 1, &digest("a", 1)));
    append_bytes_field(
        &mut answer,
        1,
        &bytes_field(
            bytes_field(Vec::new(), 1, &digest("b", 1)),
            2,
            &varint(Vec::new(), 1, 13),
        ),
    );
    cache.claim(&keys(&["c/1"]));
    through_cache(&cache, BATCH_UPDATE_PATH, &frame(&request), move || {
        Reply::messages(&[&answer], 0, &[])
    })
    .await;
    assert_eq!(
        asked_after(&cache, &["a/1", "b/1", "c/1"]).await,
        ["b/1", "c/1"],
        "c/1, left out of the answer, must not hold its waiters back either"
    );
}

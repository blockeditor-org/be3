use super::*;

#[test]
fn uploads_are_read_from_their_requests_and_answers() {
    let mut request = Vec::new();
    for digest in digests_of(&["a/1", "b/2"]) {
        append_bytes_field(
            &mut request,
            2,
            &bytes_field(bytes_field(Vec::new(), 1, &digest), 2, b"data"),
        );
    }
    append_bytes_field(&mut request, 1, b"main");
    assert_eq!(batch_update_keys(&request).unwrap(), ["a/1", "b/2"]);

    let refused = varint(Vec::new(), 1, 13);
    let mut answer = bytes_field(Vec::new(), 1, &bytes_field(Vec::new(), 1, &digest("a", 1)));
    append_bytes_field(
        &mut answer,
        1,
        &bytes_field(bytes_field(Vec::new(), 1, &digest("b", 2)), 2, &refused),
    );
    let (accepted, refused) = batch_update_accepted(&answer).unwrap();
    assert_eq!((accepted, refused), (keys(&["a/1"]), keys(&["b/2"])));

    for (name, want) in [
        ("main/uploads/1f2e/blobs/abc/12", "abc/12"),
        ("uploads/1f2e/blobs/abc/12", "abc/12"),
        ("main/uploads/1f2e/compressed-blobs/zstd/abc/12", "abc/12"),
        (
            "uploads/1f2e/blobs/abc/12/some/metadata/afterward",
            "abc/12",
        ),
    ] {
        let (key, _) = write_key(&bytes_field(Vec::new(), 1, name.as_bytes())).unwrap();
        assert_eq!(key, want, "{name}");
    }
    assert!(
        write_key(&bytes_field(Vec::new(), 1, b"uploads/x/other/abc")).is_err(),
        "a resource name without a blob was read"
    );
}

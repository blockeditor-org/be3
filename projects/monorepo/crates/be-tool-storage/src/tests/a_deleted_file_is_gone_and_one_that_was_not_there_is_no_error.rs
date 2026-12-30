use super::*;

#[test]
fn a_deleted_file_is_gone_and_one_that_was_not_there_is_no_error() {
    let stub = Stub::start();
    let storage = Storage::new(Some(KEY.to_owned()));
    let url = format!("{}/files/be", stub.url);
    let put = storage.put(
        &url,
        Body::Bytes(b"be"),
        &be_lib_sha256::sha256(b"be"),
        "application/octet-stream",
    );
    assert_eq!(put, Ok(()));

    assert_eq!(storage.delete(&url), Ok(()));
    assert!(stub.files.lock().unwrap().is_empty());
    assert_eq!(storage.delete(&url), Ok(()));
    assert_eq!(stub.sent("DELETE"), 2);
}

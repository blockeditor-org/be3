use super::*;

#[test]
fn a_failed_upload_is_named_and_keeps_its_file() {
    let refused = pinned("one", "first");
    let stand = Stand::start("refusing", vec![(refused.sha256.clone(), 401)]);
    let pins = [stand.pin("one", "first"), stand.pin("two", "second")];

    let error = stand.cdn().publish(&stand.checkout, &pins).unwrap_err();
    assert!(
        error.starts_with("1 of 2 uploads failed; the first: could not upload one to "),
        "{error}"
    );
    assert!(error.contains("401"), "{error}");
    let held = stand.held.lock().unwrap();
    assert_eq!(
        held.keys().collect::<Vec<_>>(),
        [&pins[1].sha256],
        "the other file is uploaded all the same"
    );
    assert!(
        cache(&stand.checkout).join(&refused.sha256).is_file(),
        "what was not uploaded stays in the cache"
    );
}

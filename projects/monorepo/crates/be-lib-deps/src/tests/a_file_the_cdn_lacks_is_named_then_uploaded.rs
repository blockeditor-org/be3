use super::*;

#[test]
fn a_file_the_cdn_lacks_is_named_then_uploaded() {
    let stand = Stand::start("lacking", Vec::new());
    let pins = [stand.pin("one", "first"), stand.pin("two", "second")];
    stand
        .held
        .lock()
        .unwrap()
        .insert(pins[0].sha256.clone(), b"first".to_vec());

    let lacking = stand.cdn().audit(&stand.checkout, &pins, true).unwrap_err();
    assert!(lacking.contains("lacks 1 of 2 hosted files"), "{lacking}");
    let named = format!("{}{} (two)", stand.url, pins[1].sha256);
    assert!(lacking.ends_with(&named), "{lacking}");
    assert_eq!(stand.held.lock().unwrap().len(), 1, "check uploads nothing");

    let mirrored = stand.cdn().audit(&stand.checkout, &pins, false).unwrap();
    assert_eq!(mirrored, "Uploaded 1 files the CDN lacked.");
    assert_eq!(stand.held.lock().unwrap()[&pins[1].sha256], b"second");
    let served = stand.cdn().audit(&stand.checkout, &pins, true).unwrap();
    assert_eq!(served, "The CDN serves all 2 hosted files.");
}

use super::*;

#[test]
fn a_new_version_pins_its_files_again() {
    let manifest = parse_manifest(&serde_json::json!({
        "tool": {"license": "MIT", "version": "2.0", "url": "https://example.com/{file}-{version}.zip", "files": ["a", "b"]},
        "ours": {"license": "MIT", "version": "1", "files": ["lib"]},
    }))
    .unwrap();
    let pinned = |url: &str| File {
        url: Some(url.to_owned()),
        sha256: "b".repeat(64),
        size: 1,
    };
    let mut lock = Lock::new();
    lock.insert(
        "tool".to_owned(),
        (
            "1.0".to_owned(),
            BTreeMap::from([
                ("a".to_owned(), pinned("https://example.com/a-2.0.zip")),
                ("b".to_owned(), pinned("https://example.com/b-1.0.zip")),
            ]),
        ),
    );
    let (fetch, unpinned) = stale(&manifest, &lock);
    assert_eq!(
        fetch,
        [(
            "tool".to_owned(),
            "b".to_owned(),
            "https://example.com/b-2.0.zip".to_owned()
        )]
    );
    assert_eq!(unpinned, ["ours's \"lib\""]);
}

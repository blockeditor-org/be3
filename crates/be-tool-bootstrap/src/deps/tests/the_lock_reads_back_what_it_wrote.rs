use super::*;

#[test]
fn the_lock_reads_back_what_it_wrote() {
    let sha256 = "a".repeat(64);
    let mut lock = Lock::new();
    lock.insert(
        "tool".to_owned(),
        (
            "1.0".to_owned(),
            BTreeMap::from([(
                String::new(),
                File {
                    url: Some("https://example.com/tool-1.0.tar.gz".to_owned()),
                    sha256: sha256.clone(),
                    size: 7,
                },
            )]),
        ),
    );
    let text = render_lock(&lock);
    assert_eq!(
        parse_lock(&serde_json::from_str(&text).unwrap()).unwrap(),
        lock
    );
    assert!(
        parse_lock(&serde_json::json!({"tool": {"files": {"": {"sha256": "short", "size": 1}}}}))
            .is_err()
    );
}

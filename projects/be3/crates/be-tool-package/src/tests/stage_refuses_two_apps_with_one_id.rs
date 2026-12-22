use crate::stage::layout;

#[test]
fn stage_refuses_two_apps_with_one_id() {
    let directory = std::env::temp_dir().join(format!("stage-one-id-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let manifests = ["notes", "drafts"].map(|name| {
        let manifest = directory.join(format!("{name}.json"));
        let document = format!(r#"{{"id": "be3.notes", "entry_point": "{name}.wasm"}}"#);
        std::fs::write(&manifest, document).unwrap();
        format!("{}=", manifest.display())
    });
    let error = layout(&manifests).unwrap_err();
    assert!(
        error.contains("has the id be3.notes, as another app staged does"),
        "{error}"
    );
    let _ = std::fs::remove_dir_all(directory);
}

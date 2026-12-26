use super::*;

#[test]
fn a_new_build_takes_the_code_of_unchanged_modules_and_removes_the_rest() {
    let directory = std::env::temp_dir().join(format!("code-of-builds-{}", std::process::id()));
    let code = |module: &str| format!("{}.v8", be_wasm_dylink::identity(module.as_bytes()));
    for entry in [
        "1.2-flags-old/kept",
        "1.2-flags-old/changed",
        "1.1-flags-old/other",
    ] {
        let (build, module) = entry.split_once('/').unwrap();
        cache::write(&directory.join(build).join(code(module)), entry.as_bytes()).unwrap();
    }
    let pipelines = directory
        .join(be_wasm_dylink::identity(b"driver"))
        .with_extension("pipelines");
    cache::write(&pipelines, b"made").unwrap();
    let new = directory.join("1.2-flags-new");
    let found = |module: &str| cache::read(&cache::place(&new, &code(module)));
    assert_eq!(found("kept").as_deref(), Some(&b"1.2-flags-old/kept"[..]));
    assert_eq!(found("kept").as_deref(), Some(&b"1.2-flags-old/kept"[..]));
    assert_eq!(found("other"), None, "code of another V8 is not taken");

    cache::prune(&directory, &new);
    let left = |directory: &std::path::Path| std::fs::read_dir(directory).unwrap().count();
    assert_eq!(left(&directory), 2);
    assert!(
        cache::read(&pipelines).is_some(),
        "the driver's pipelines are of every build"
    );
    assert_eq!(left(&new), 1);
    assert!(found("kept").is_some());
    std::fs::remove_dir_all(directory).unwrap();
}

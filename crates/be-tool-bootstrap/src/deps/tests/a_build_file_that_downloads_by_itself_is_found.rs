use super::*;

#[test]
fn a_build_file_that_downloads_by_itself_is_found() {
    let root = std::env::temp_dir().join(format!("be3-direct-downloads-{}", std::process::id()));
    let write = |path: &str, text: &str| {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write("crates/a/BUCK", "http_file(\n    name = \"x\",\n)\n");
    write(
        "crates/b/BUCK",
        "# http_archive( in a comment\ndependency_file(name = \"x\")\n",
    );
    write(
        "crates/c/defs.bzl",
        "    configured_once(\n        http_archive,\n",
    );
    write(
        "third-party/dependencies.bzl",
        "native.http_file(name = name)\n",
    );
    let found = direct_downloads(&root);
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(found, ["crates/a/BUCK", "crates/c/defs.bzl"]);
}

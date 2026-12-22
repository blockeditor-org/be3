use super::*;

#[test]
fn a_build_file_that_downloads_by_itself_is_found() {
    let root = std::env::temp_dir().join(format!("be3-direct-downloads-{}", std::process::id()));
    let mut files = Vec::new();
    let mut write = |path: &str, text: &str| {
        files.push(path.to_owned());
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(
        "projects/p/crates/a/BUCK",
        "http_file(\n    name = \"x\",\n)\n",
    );
    write(
        "projects/p/crates/b/BUCK",
        "# http_archive( in a comment\ndependency_file(name = \"x\")\n",
    );
    write(
        "projects/p/crates/c/defs.bzl",
        "    configured_once(\n        http_archive,\n",
    );
    write(
        "third-party/dependencies.bzl",
        "native.http_file(name = name)\n",
    );
    write(
        "platforms.bzl",
        "download = native.http_file\ndownload(name = \"x\")\n",
    );
    write("scripts/internal/BUCK", "not_http_file(name = \"x\")\n");
    let found = direct_downloads(&root, &files);
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(
        found,
        [
            "projects/p/crates/a/BUCK",
            "projects/p/crates/c/defs.bzl",
            "platforms.bzl"
        ]
    );
}

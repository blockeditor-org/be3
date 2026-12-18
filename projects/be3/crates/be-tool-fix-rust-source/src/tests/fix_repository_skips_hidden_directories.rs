use super::*;
use crate::fix_repository as fix;
use std::fs;

#[test]
fn fix_repository_skips_hidden_directories() {
    let root = temporary_directory();
    let cache = root.join("projects/be3/crates/widget/.zig-cache/package/src");
    fs::create_dir_all(&cache).unwrap();
    let source = "pub fn value() {} // remove\n";
    fs::write(cache.join("main.rs"), source).unwrap();
    fs::create_dir_all(root.join("projects/be3/crates/widget/src")).unwrap();
    fs::write(
        root.join("projects/be3/crates/widget/src/lib.rs"),
        "pub fn value() {}\n",
    )
    .unwrap();

    fix(&root, true).unwrap();

    assert_eq!(fs::read_to_string(cache.join("main.rs")).unwrap(), source);

    fs::remove_dir_all(root).unwrap();
}

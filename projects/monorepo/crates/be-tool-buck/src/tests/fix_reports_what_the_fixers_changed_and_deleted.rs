#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

fn script(path: &Path, body: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn fix_reports_what_the_fixers_changed_and_deleted() {
    let directory = std::env::temp_dir().join(format!("fix-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    let sources = directory.join("sources");
    std::fs::create_dir_all(sources.join("crates/a/src")).unwrap();
    std::fs::write(sources.join("crates/a/src/lib.rs"), "fn a() {}\n").unwrap();
    std::fs::write(sources.join("crates/a/src/gone.rs"), "gone\n").unwrap();
    std::fs::write(sources.join("crates/a/src/same.rs"), "same\n").unwrap();
    std::fs::write(sources.join("crates/a/BUCK"), "cargo_crate()\n").unwrap();
    // A fixer of the directory that removes a file and adds one, and two of files that each
    // append to the files they are given: the second is given only the BUCK file, its suffix's.
    script(
        &directory.join("fix-tree"),
        "cd \"$1\" && rm crates/a/src/gone.rs && echo new > crates/a/src/new.rs",
    );
    script(
        &directory.join("format"),
        "label=$1; shift; for file; do case $file in *lib.rs|*BUCK) echo \"// $label\" >> \"$file\";; esac; done",
    );
    let fixer = |name: &str, lines: &[&str]| {
        let path = directory.join(name);
        std::fs::write(&path, lines.join("\n") + "\n").unwrap();
        path.to_string_lossy().into_owned()
    };
    let tree = directory.join("fix-tree").to_string_lossy().into_owned();
    let format = directory.join("format").to_string_lossy().into_owned();
    let out = directory.join("out");
    let arguments: Vec<String> = vec![
        out.to_string_lossy().into_owned(),
        sources.to_string_lossy().into_owned(),
        "--fixer".into(),
        fixer("tree", &["directory", ".rs", &tree]),
        "--fixer".into(),
        fixer("rust", &["files", ".rs", &format, "rust"]),
        "--fixer".into(),
        fixer("starlark", &["files", "BUCK,.bzl", &format, "starlark"]),
    ];
    crate::fix::run(&arguments).unwrap();
    let read = |path: &str| std::fs::read_to_string(out.join(path)).unwrap();
    assert_eq!(read("deleted"), "crates/a/src/gone.rs\n");
    assert_eq!(read("original/crates/a/src/gone.rs"), "gone\n");
    assert_eq!(read("changed/crates/a/src/lib.rs"), "fn a() {}\n// rust\n");
    assert_eq!(read("original/crates/a/src/lib.rs"), "fn a() {}\n");
    assert_eq!(read("changed/crates/a/src/new.rs"), "new\n");
    assert!(!out.join("original/crates/a/src/new.rs").exists());
    assert_eq!(
        read("changed/crates/a/BUCK"),
        "cargo_crate()\n// starlark\n"
    );
    assert!(!out.join("changed/crates/a/src/same.rs").exists());
    let _ = std::fs::remove_dir_all(directory);
}

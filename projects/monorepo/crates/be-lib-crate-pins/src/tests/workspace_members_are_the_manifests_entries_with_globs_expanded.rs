use crate::{member_entries, workspace_members};

#[test]
fn workspace_members_are_the_manifests_entries_with_globs_expanded() {
    let manifest = "[package]\nmembers = [\"not-these\"]\n\n[workspace]\nmembers = [\n    # A comment.\n    \"projects/a/crates/*\",\n    \"tools/one\", \"tools/two\",\n]\n";
    assert_eq!(
        member_entries(manifest),
        ["projects/a/crates/*", "tools/one", "tools/two"]
    );
    let root =
        std::env::temp_dir().join(format!("be-lib-crate-pins-members-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for directory in ["projects/a/crates/y", "projects/a/crates/x", "tools/one"] {
        std::fs::create_dir_all(root.join(directory)).unwrap();
    }
    std::fs::write(root.join("projects/a/crates/file"), "").unwrap();
    std::fs::write(root.join("Cargo.toml"), manifest).unwrap();
    assert_eq!(
        workspace_members(&root),
        [
            "projects/a/crates/x",
            "projects/a/crates/y",
            "tools/one",
            "tools/two"
        ]
    );
    std::fs::remove_dir_all(&root).unwrap();
}

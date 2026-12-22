use super::*;

#[cfg(unix)]
#[test]
fn a_saved_key_is_its_owners_alone() {
    use std::os::unix::fs::PermissionsExt as _;
    let root = std::env::temp_dir().join(format!("prompt-private-{}", std::process::id()));
    let directory = root.join("config/be3");
    // Another tool made it first, open to all.
    std::fs::create_dir_all(&directory).unwrap();
    let open = |path: &Path| {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    };
    open(&directory);
    open(&root.join("config"));
    make_private(&directory).unwrap();
    save_private(&directory.join("key"), "secret\n").unwrap();
    let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    let modes = [
        root.join("config"),
        directory.clone(),
        directory.join("key"),
    ]
    .map(|path| mode(&path));
    std::fs::remove_dir_all(&root).unwrap();
    assert_eq!(modes, [0o755, 0o700, 0o600]);
}

use super::*;

#[cfg(unix)]
#[test]
fn a_saved_key_is_its_owners_alone() {
    use std::os::unix::fs::PermissionsExt as _;
    let root = std::env::temp_dir().join(format!("prompt-private-{}", std::process::id()));
    let directory = root.join("config/be3");
    save_private(&directory.join("key"), "secret\n").unwrap();
    let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    let modes = [mode(&directory), mode(&directory.join("key"))];
    std::fs::remove_dir_all(&root).unwrap();
    assert_eq!(modes, [0o700, 0o600]);
}

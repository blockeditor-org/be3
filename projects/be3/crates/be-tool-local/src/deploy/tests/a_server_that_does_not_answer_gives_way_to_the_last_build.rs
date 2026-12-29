use super::*;

/// Runs `swap` in a directory of its own, where `systemctl` and `journalctl` do nothing and `curl`
/// reaches only a server that says it answers.
fn swapped(name: &str, last: Option<&str>, new: &str) -> (bool, Vec<Option<String>>) {
    let root = std::env::temp_dir().join(format!("be-swap-{}-{name}", std::process::id()));
    let programs = root.join("programs");
    std::fs::create_dir_all(&programs).unwrap();
    for (program, body) in [
        ("systemctl", "exit 0"),
        ("journalctl", "exit 0"),
        ("curl", "grep -q answers be-server"),
    ] {
        use std::os::unix::fs::PermissionsExt;
        let path = programs.join(program);
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    for file in ["be-server", be_lib_build_id::FILE] {
        std::fs::write(root.join(format!("{file}.new")), new).unwrap();
        if let Some(last) = last {
            std::fs::write(root.join(file), last).unwrap();
        }
    }
    let path = format!("{}:{}", programs.display(), std::env::var("PATH").unwrap());
    let status = Command::new("sh")
        .args(["-c", &swap(&root.display().to_string(), "be-server")])
        .env("PATH", path)
        .status()
        .unwrap();
    let files = ["be-server", be_lib_build_id::FILE, "be-server.old"];
    let left = files.map(|file| std::fs::read_to_string(root.join(file)).ok());
    std::fs::remove_dir_all(&root).unwrap();
    (status.success(), left.into())
}

#[test]
fn a_server_that_does_not_answer_gives_way_to_the_last_build() {
    let runs = |text: &str| vec![Some(text.to_owned()), Some(text.to_owned()), None];
    let good = swapped("good", Some("last answers"), "new answers");
    assert_eq!(good, (true, runs("new answers")));
    let bad = swapped("bad", Some("last answers"), "new");
    assert_eq!(bad, (false, runs("last answers")));
    let first = swapped("first", None, "new answers");
    assert_eq!(first, (true, runs("new answers")));
    let (deployed, _) = swapped("first-bad", None, "new");
    assert!(!deployed);
}

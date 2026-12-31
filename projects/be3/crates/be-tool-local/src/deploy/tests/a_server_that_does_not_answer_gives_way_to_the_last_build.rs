use super::*;

/// Runs `swap` in a directory of its own, where `systemctl` and `journalctl` do nothing, `curl`
/// reaches only a server that says it answers, and `nix build` makes a system that notes that it
/// was switched to and fails if the server says so. Says whether it worked, the files it leaves and
/// the systems switched to.
fn swapped(name: &str, last: Option<&str>, new: &str) -> (bool, Vec<Option<String>>, String) {
    let root = std::env::temp_dir().join(format!("be-swap-{}-{name}", std::process::id()));
    let programs = root.join("programs");
    for system in ["last", "new"] {
        std::fs::create_dir_all(root.join(system).join("bin")).unwrap();
    }
    std::fs::create_dir_all(&programs).unwrap();
    let at = root.display();
    let switch = |system: &str| {
        format!("echo {system} >> {at}/switched\n! grep -q misconfigured {at}/be-server")
    };
    let switches = ["last", "new"].map(|system| {
        let path = format!("../{system}/bin/switch-to-configuration");
        (path, switch(system))
    });
    let faked = [
        ("systemctl", "exit 0".to_owned()),
        ("journalctl", "exit 0".to_owned()),
        ("curl", "grep -q answers be-server".to_owned()),
        ("tar", "exit 0".to_owned()),
        ("nix-env", "exit 0".to_owned()),
        ("readlink", format!("echo {at}/last")),
        ("nix", format!("echo {at}/new")),
    ]
    .map(|(program, body)| (program.to_owned(), body));
    for (program, body) in faked.into_iter().chain(switches) {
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
    let switched = std::fs::read_to_string(root.join("switched")).unwrap_or_default();
    std::fs::remove_dir_all(&root).unwrap();
    (status.success(), left.into(), switched)
}

#[test]
fn a_server_that_does_not_answer_gives_way_to_the_last_build() {
    let runs = |text: &str| vec![Some(text.to_owned()), Some(text.to_owned()), None];
    let to = |systems: &str| systems.to_owned();
    let good = swapped("good", Some("last answers"), "new answers");
    assert_eq!(good, (true, runs("new answers"), to("new\n")));
    let bad = swapped("bad", Some("last answers"), "new");
    assert_eq!(bad, (false, runs("last answers"), to("new\nlast\n")));
    let configured = swapped("configured", Some("last answers"), "misconfigured answers");
    assert_eq!(configured, (false, runs("last answers"), to("new\nlast\n")));
    let first = swapped("first", None, "new answers");
    assert_eq!(first, (true, runs("new answers"), to("new\n")));
    let (deployed, ..) = swapped("first-bad", None, "new");
    assert!(!deployed);
}
